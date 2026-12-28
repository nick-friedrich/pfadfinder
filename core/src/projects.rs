use std::path::{Path, PathBuf};
use std::{collections::BTreeSet, fs, process::Command};
use walkdir::WalkDir;
#[derive(Default, Clone)]
pub struct Catalog {
    pub paths: Vec<(String, bool)>,
    pub projects: BTreeSet<PathBuf>,
    pub artifacts: Vec<PathBuf>,
}
#[derive(serde::Serialize)]
pub struct Project {
    pub path: PathBuf,
    pub stack: String,
    pub git: String,
}

pub fn project(path: PathBuf) -> Project {
    let mut stack = vec![];
    for (file, label) in [
        ("Cargo.toml", "Rust"),
        ("package.json", "Node"),
        ("artisan", "Laravel"),
        ("go.mod", "Go"),
        ("Package.swift", "Swift"),
        ("pyproject.toml", "Python"),
        ("composer.json", "PHP"),
        ("project.godot", "Godot"),
    ] {
        if path.join(file).is_file() {
            stack.push(label)
        }
    }
    if fs::read_to_string(path.join("Cargo.toml")).is_ok_and(|s| s.contains("laravel-rust")) {
        stack.push("Laravel")
    }
    if fs::read_dir(&path).is_ok_and(|mut d| {
        d.any(|e| e.is_ok_and(|f| f.file_name().to_string_lossy().ends_with(".xcodeproj")))
    }) {
        stack.push("Xcode")
    }
    let git = if path.join(".git").exists() {
        Command::new("/usr/bin/git")
            .args([
                "--no-optional-locks",
                "-c",
                "core.fsmonitor=false",
                "status",
                "--short",
                "--branch",
                "--untracked-files=normal",
                "--ignore-submodules=all",
            ])
            .current_dir(&path)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| {
                let text = String::from_utf8_lossy(&o.stdout);
                let mut lines = text.lines();
                let head = lines.next().unwrap_or("").trim_start_matches("## ");
                let count = lines.count();
                let branch = head.split("...").next().unwrap_or(head);
                let ahead = head
                    .split_once(" [")
                    .map(|(_, x)| format!(" · {}", x.trim_end_matches(']')))
                    .unwrap_or_default();
                format!(
                    "{branch}{ahead} · {}",
                    if count == 0 {
                        "Clean".into()
                    } else {
                        if count == 1 {
                            "1 change".to_owned()
                        } else {
                            format!("{count} changes")
                        }
                    }
                )
            })
            .unwrap_or_else(|| "Git unavailable".into())
    } else {
        "Local".into()
    };
    Project {
        path,
        stack: stack.join(" · "),
        git,
    }
}

/// Folders scanned when no projects folder has been chosen.
pub const DEFAULT_ROOTS: [&str; 5] = ["projects", "dev", "Developer", "Code", "src"];

/// Scans `folder`, or the default roots in `home` when it is `None`.
pub fn discover(home: &Path, folder: Option<&Path>) -> Catalog {
    let mut c = Catalog::default();
    let roots: Vec<PathBuf> = match folder {
        Some(folder) => vec![folder.to_path_buf()],
        None => DEFAULT_ROOTS
            .iter()
            .map(|name| home.join(name))
            .filter(|root| !root.is_symlink())
            .collect(),
    };
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        let mut walk = WalkDir::new(root).min_depth(1).into_iter();
        while let Some(entry) = walk.next() {
            let Ok(e) = entry else { continue };
            let path = e.path();
            let Some(name) = e.file_name().to_str() else {
                continue;
            };
            let dir = e.file_type().is_dir();
            if e.file_type().is_symlink() {
                continue;
            }
            if name == ".git" {
                c.projects.insert(path.parent().unwrap().into());
            }
            if dir
                && (matches!(name, "node_modules" | ".venv")
                    || (name == "target" && path.parent().unwrap().join("Cargo.toml").is_file()))
            {
                c.artifacts.push(path.into());
                walk.skip_current_dir();
                continue;
            }
            if name.starts_with('.')
                || (dir
                    && (matches!(name, "vendor" | "dist" | "build" | "DerivedData")
                        || name.ends_with(".app")))
            {
                if dir {
                    walk.skip_current_dir()
                }
                continue;
            }
            if matches!(
                name,
                "Cargo.toml"
                    | "package.json"
                    | "go.mod"
                    | "Package.swift"
                    | "pyproject.toml"
                    | "composer.json"
                    | "project.godot"
            ) || name.ends_with(".xcodeproj")
            {
                c.projects.insert(path.parent().unwrap().into());
            }
            if let Some(s) = path.to_str() {
                c.paths.push((s.into(), dir))
            }
        }
    }
    let derived = home.join("Library/Developer/Xcode/DerivedData");
    if let Ok(entries) = fs::read_dir(derived) {
        for e in entries.flatten().filter(|e| {
            e.file_type().is_ok_and(|t| t.is_dir())
                && !e.file_name().to_string_lossy().starts_with('.')
        }) {
            c.artifacts.push(e.path())
        }
    }
    c
}
