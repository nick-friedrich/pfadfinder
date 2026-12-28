#[path = "../src/catalog.rs"]
#[allow(dead_code)]
mod catalog;
use pfadfinder_core::{projects, search};
use std::time::Instant;

#[tokio::main]
async fn main() {
    let home = std::env::home_dir().unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let app = catalog::boot(tmp.path()).await.unwrap();
    let data = projects::discover(&home, None);
    let snapshots = || {
        data.projects
            .iter()
            .cloned()
            .map(projects::project)
            .collect::<Vec<_>>()
    };
    let items = snapshots();
    assert!(!items.is_empty());
    eprintln!("{} paths, {} projects", data.paths.len(), items.len());
    app.scope(async || {
        catalog::sync(&items).await.unwrap();
        for item in items.iter().cycle().take(100) {
            catalog::record(item.path.to_str().unwrap()).await.unwrap();
        }
    })
    .await;
    println!("operation,run,ms,count");
    macro_rules! time {
        ($label:expr,$i:expr,$expr:expr) => {{
            let t = Instant::now();
            let count = std::hint::black_box($expr);
            let ms = t.elapsed().as_secs_f64() * 1000.;
            if $i > 0 {
                println!("{},{},{:.4},{}", $label, $i, ms, count);
            }
        }};
    }
    for i in 0..=21 {
        time!(
            "laravel_cached_list",
            i,
            app.scope(catalog::list).await.unwrap().len()
        );
        time!(
            "palette_lrvltpc",
            i,
            search::catalog_hits(&data, "lrvltpc").len()
        );
        time!(
            "palette_ext_rs",
            i,
            search::catalog_hits(&data, "ext:rs").len()
        );
        time!(
            "laravel_sync_list",
            i,
            app.scope(async || {
                catalog::sync(&items).await.unwrap();
                catalog::list().await.unwrap()
            })
            .await
            .len()
        );
    }
    for i in 0..=5 {
        time!("discover", i, projects::discover(&home, None).paths.len());
        time!("stack_git", i, snapshots().len());
    }
}
