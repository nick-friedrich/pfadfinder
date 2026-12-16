use pfadfinder_core::{files::scan, projects::discover, search::{catalog_hits, filter, rank}, storage::measure};
use std::fs;

#[test]
fn extension_filters_match_in_folder_and_palette() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("projects/example");
    fs::create_dir_all(root.join("src/folder.rs")).unwrap();
    for name in ["main.rs", "lib.RS", "main.rs.bak", "notes.txt"] {
        fs::write(root.join("src").join(name), "test").unwrap();
    }
    let catalog = discover(temp.path(), None);
    let files = scan(&root, true, 0).unwrap().0;
    for (term, count) in [
        ("ext:rs", 2),
        ("EXT:.RS", 2),
        ("ext: rs", 2),
        ("ext:rs in:src main", 1),
        ("ext:cpp", 0),
    ] {
        assert_eq!(catalog_hits(&catalog, term).len(), count, "{term}");
        assert_eq!(filter(&files, term, "all", 0).len(), count, "{term}");
    }
}
#[test]
fn nested_projects_and_storage() {
    let temp = tempfile::tempdir().unwrap();
    let p = temp.path().join("projects/laravel-topcoat");
    fs::create_dir_all(p.join("target/debug")).unwrap();
    fs::write(p.join("Cargo.toml"), "laravel-rust").unwrap();
    fs::write(p.join("target/debug/a"), [0; 100]).unwrap();
    fs::hard_link(p.join("target/debug/a"), p.join("target/a")).unwrap();
    let c = discover(temp.path(), None);
    assert!(c.projects.contains(&p));
    assert_eq!(measure(c.artifacts)[0].bytes, 100);
    assert!(rank("laravel-topcoat", "lrvltpc").is_some());
    assert!(rank("UserController.php", "usrctl").is_some());
    let files = scan(&p, true, 0).unwrap().0;
    assert_eq!(filter(&files, "ext:toml crg size:>3", "all", 0).len(), 1);
    assert!(filter(&files, "size:>1gb", "all", 0).is_empty());
}
#[test]
fn chosen_folder_replaces_default_roots() {
    let temp = tempfile::tempdir().unwrap();
    let default = temp.path().join("projects/alpha");
    let chosen = temp.path().join("desenvolvimento/beta");
    for p in [&default, &chosen] {
        fs::create_dir_all(p).unwrap();
        fs::write(p.join("Cargo.toml"), "").unwrap();
    }
    let c = discover(temp.path(), None);
    assert!(c.projects.contains(&default) && !c.projects.contains(&chosen));
    let c = discover(temp.path(), Some(&temp.path().join("desenvolvimento")));
    assert!(c.projects.contains(&chosen) && !c.projects.contains(&default));
}
