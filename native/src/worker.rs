use crate::catalog;
use pfadfinder_core::{
    conversion,
    files::{self, Entry},
    projects::{self, Project},
    storage::{self, Artifact},
};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

pub enum Request {
    Trash(crate::trash::Target),
    SaveApps(&'static str, &'static str),
    SetFolder(Option<PathBuf>),
    Launch(&'static str, PathBuf, bool),
    Reveal(PathBuf),
    Search(String),
    Refresh,
    Visit(PathBuf),
    Browse(PathBuf, bool, u64),
    Storage,
    Convert(PathBuf, &'static str),
}
pub enum Update {
    Trashed(PathBuf),
    Apps(String, String),
    Folder(Option<PathBuf>),
    Hits(String, Vec<(String, bool, bool)>),
    Projects(Vec<Project>, bool),
    Files(Vec<Entry>, u64, usize),
    Storage(Vec<Artifact>),
    Saved(PathBuf),
    Error(String),
}
pub fn start(home: PathBuf) -> (UnboundedSender<Request>, UnboundedReceiver<Update>) {
    let (send, work) = unbounded_channel();
    let (output, updates) = unbounded_channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(3)
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(run(home, work, output));
    });
    (send, updates)
}

async fn run(home: PathBuf, mut work: UnboundedReceiver<Request>, output: UnboundedSender<Update>) {
    let database = crate::system::data_dir(&home);
    #[cfg(feature = "desktop-bench")]
    let database = std::env::var_os("PFADFINDER_BENCH_DB")
        .map(PathBuf::from)
        .unwrap_or(database);
    let app = match catalog::boot(&database).await {
        Ok(app) => app,
        Err(e) => {
            let _ = output.send(Update::Error(e.to_string()));
            return;
        }
    };
    match app.scope(catalog::preferences).await {
        Ok(Some(p)) => {
            let _ = output.send(Update::Apps(p.terminal, p.editor));
        }
        Ok(None) => {}
        Err(e) => {
            let _ = output.send(Update::Error(e.to_string()));
        }
    }
    let mut folder = match app.scope(catalog::projects_folder).await {
        Ok(path) => path.map(PathBuf::from),
        Err(e) => {
            let _ = output.send(Update::Error(e.to_string()));
            None
        }
    };
    let _ = output.send(Update::Folder(folder.clone()));
    let cached = app.scope(catalog::list).await.unwrap_or_default();
    let _ = output.send(Update::Projects(cached, false));
    let mut index = std::sync::Arc::new(projects::Catalog::default());
    let mut pending = false;
    let mut repeat = false;
    let (done, mut results) = unbounded_channel::<Discovered>();
    loop {
        let request = tokio::select! {
            Some((items,catalog)) = results.recv() => {
                pending = false;
                if std::mem::take(&mut repeat){Request::Refresh}else{
                index = std::sync::Arc::new(catalog);
                let result = app.scope(async || {
                    catalog::sync(&items).await?;
                    catalog::list().await
                }).await;
                let _ = output.send(match result {
                    Ok(items) => Update::Projects(items, true),
                    Err(e) => Update::Error(e.to_string()),
                });
                continue;}
            }
            request = work.recv() => match request {
                Some(request) => request,
                None => break,
            }
        };
        let out = output.clone();
        match request {
            Request::SaveApps(t, e) => {
                if let Err(err) = app.scope(async || catalog::save_apps(t, e).await).await {
                    let _ = out.send(Update::Error(format!("Could not save preferences. {err}")));
                }
            }
            Request::Launch(name, path, folder) => {
                let home = home.clone();
                tokio::task::spawn_blocking(move || {
                    if let Err(e) = crate::settings::launch(name, &home, &path, folder) {
                        let _ = out.send(Update::Error(e));
                    }
                });
            }
            Request::Reveal(path) => {
                // Waits for the file manager's D-Bus reply, which can take seconds.
                tokio::task::spawn_blocking(move || {
                    if let Err(e) = crate::system::reveal(&path) {
                        let _ = out.send(Update::Error(e.to_string()));
                    }
                });
            }
            Request::SetFolder(path) => {
                let text = path.as_ref().map(|p| p.to_string_lossy().into_owned());
                match app
                    .scope(async || catalog::save_projects_folder(text.as_deref()).await)
                    .await
                {
                    Ok(()) => {
                        folder = path;
                        let _ = out.send(Update::Folder(folder.clone()));
                        rescan(&mut pending, &mut repeat, &home, &folder, &done);
                    }
                    Err(err) => {
                        let _ = out.send(Update::Error(format!(
                            "Could not save the projects folder. {err}"
                        )));
                    }
                }
            }
            Request::Refresh => rescan(&mut pending, &mut repeat, &home, &folder, &done),
            Request::Trash(target) => match target.execute(&home) {
                Ok(path) => {
                    std::sync::Arc::make_mut(&mut index)
                        .paths
                        .retain(|(p, _)| !std::path::Path::new(p).starts_with(&path));
                    let _ = out.send(Update::Trashed(path));
                }
                Err(e) => {
                    let _ = out.send(Update::Error(e));
                }
            },
            Request::Search(query) => {
                let index = index.clone();
                tokio::task::spawn_blocking(move || {
                    let hits = pfadfinder_core::search::catalog_hits(&index, &query);
                    let _ = out.send(Update::Hits(query, hits));
                });
            }
            Request::Visit(path) => {
                let path = path.to_string_lossy();
                if let Err(e) = app.scope(async || catalog::record(&path).await).await {
                    let _ = out.send(Update::Error(e.to_string()));
                }
            }
            Request::Browse(path, deep, id) => {
                tokio::task::spawn_blocking(move || match files::scan(&path, deep, id) {
                    Ok((mut entries, skip)) => {
                        entries.sort_by_cached_key(|e| (e.folder == 0, e.path.to_lowercase()));
                        let _ = out.send(Update::Files(entries, id, skip));
                    }
                    Err(e) if e != "Cancelled" => {
                        let _ = out.send(Update::Error(e));
                    }
                    _ => {}
                });
            }
            Request::Storage => {
                let paths = index.artifacts.clone();
                tokio::task::spawn_blocking(move || {
                    let _ = out.send(Update::Storage(storage::measure(paths)));
                });
            }
            Request::Convert(path, fmt) => {
                tokio::task::spawn_blocking(move || {
                    let _ = out.send(match conversion::convert(&path, fmt) {
                        Ok(p) => Update::Saved(p),
                        Err(e) => Update::Error(e),
                    });
                });
            }
        }
    }
}

type Discovered = (Vec<Project>, projects::Catalog);

/// Starts a scan, or asks for another one once the running scan finishes.
fn rescan(
    pending: &mut bool,
    repeat: &mut bool,
    home: &Path,
    folder: &Option<PathBuf>,
    done: &UnboundedSender<Discovered>,
) {
    if std::mem::replace(pending, true) {
        *repeat = true;
        return;
    }
    let (home, folder, tx) = (home.to_path_buf(), folder.clone(), done.clone());
    tokio::task::spawn_blocking(move || {
        let c = projects::discover(&home, folder.as_deref());
        let projects = c.projects.iter().cloned().map(projects::project).collect();
        let _ = tx.send((projects, c));
    });
}
