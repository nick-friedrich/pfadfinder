use laravel::{
    Application,
    config::{
        Env,
        database::{ConnectionConfig, SqliteOptions},
    },
    db,
    model::{BelongsTo, model},
};
use laravel_database::db::migrations::Migrator;
use pfadfinder_core::projects::Project as Snapshot;
use std::path::Path;

db::migrations!(fn migrations = "database/migrations");

#[model]
pub struct Project {
    pub id: u64,
    pub path: String,
    pub stack: String,
    pub git: String,
    pub present: bool,
}
#[model]
pub struct Visit {
    pub id: u64,
    pub project_id: u64,
    pub opened_at: i64,
    #[belongs_to]
    pub project: BelongsTo<Project>,
}

#[model]
pub struct Preference {
    pub id: u64,
    pub terminal: String,
    pub editor: String,
}
pub async fn preferences() -> laravel::Result<Option<Preference>> {
    Ok(Preference::query().get().await?.into_iter().next())
}
pub async fn save_apps(terminal: &str, editor: &str) -> laravel::Result<()> {
    db::default_connection()?.query("INSERT INTO preferences(id,terminal,editor) VALUES(1,?,?) ON CONFLICT(id) DO UPDATE SET terminal=excluded.terminal,editor=excluded.editor").bind(terminal.to_owned()).bind(editor.to_owned()).statement().await?;
    Ok(())
}

pub async fn boot(folder: &Path) -> laravel::Result<Application> {
    std::fs::create_dir_all(folder)?;
    let options = SqliteOptions::new()
        .filename(folder.join("catalog.sqlite"))
        .create_if_missing(true);
    let app = Application::configure()
        .replace_env(Env::from_iter([(
            "APP_BASE_PATH",
            folder.to_string_lossy().into_owned(),
        )]))
        .with_config(move |config, _| {
            config.database.default = "local".into();
            config
                .database
                .add_connection("local", ConnectionConfig::sqlite(options));
        })
        .with_migrations(migrations())
        .create();
    app.boot().await?;
    app.scope(async || {
        Migrator {
            connection: db::default_connection()?,
            migrations: &migrations(),
        }
        .migrate(|_| {})
        .await
    })
    .await?;
    Ok(app)
}

pub async fn sync(items: &[Snapshot]) -> laravel::Result<()> {
    let mut tx = db::default_connection()?.begin().await?;
    tx.query("UPDATE projects SET present=0")
        .statement()
        .await?;
    for item in items {
        tx.query("INSERT INTO projects(path,stack,git,present) VALUES(?,?,?,1) ON CONFLICT(path) DO UPDATE SET stack=excluded.stack,git=excluded.git,present=1")
 .bind(item.path.to_string_lossy().into_owned()).bind(item.stack.clone()).bind(item.git.clone()).statement().await?;
    }
    tx.commit().await
}

pub async fn record(path: &str) -> laravel::Result<()> {
    db::default_connection()?.query("INSERT INTO visits(project_id, opened_at) SELECT id,unixepoch() FROM projects WHERE path=? AND present=1").bind(path.to_owned()).statement().await?;
    Ok(())
}

pub async fn list() -> laravel::Result<Vec<Snapshot>> {
    let mut projects = Project::query()
        .filter(Project::present.eq(true))
        .get()
        .await?;
    let visits = Visit::query()
        .order_by(Visit::id.desc())
        .limit(100)
        .get()
        .await?;
    projects.sort_by_key(|p| {
        (
            visits
                .iter()
                .position(|v| v.project_id == p.id)
                .unwrap_or(usize::MAX),
            p.path.rsplit('/').next().unwrap_or("").to_lowercase(),
        )
    });
    Ok(projects
        .into_iter()
        .map(|p| Snapshot {
            path: p.path.into(),
            stack: p.stack,
            git: p.git,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn history_survives_rescan_and_restart() {
        let temp = tempfile::tempdir().unwrap();
        let items = ["alpha", "beta"].map(|p| Snapshot {
            path: p.into(),
            stack: "Rust".into(),
            git: "main".into(),
        });
        let app = boot(temp.path()).await.unwrap();
        app.scope(async || {
            sync(&items).await.unwrap();
            record("beta").await.unwrap();
            assert!(preferences().await.unwrap().is_none());
            save_apps("Terminal", "VS Code").await.unwrap();
            save_apps("Ghostty", "Zed").await.unwrap();
        })
        .await;
        drop(app);
        let app = boot(temp.path()).await.unwrap();
        app.scope(async || {
            sync(&items).await.unwrap();
            let prefs = preferences().await.unwrap().unwrap();
            assert_eq!(
                (prefs.terminal.as_str(), prefs.editor.as_str()),
                ("Ghostty", "Zed")
            );
            assert_eq!(list().await.unwrap()[0].path, Path::new("beta"));
            sync(&items[..1]).await.unwrap();
            assert_eq!(list().await.unwrap().len(), 1);
        })
        .await;
    }
}
