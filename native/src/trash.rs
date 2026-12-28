use crate::{
    browser::{Browser, Page, name},
    worker::Request,
};
use gpui::{Context, PromptButton, PromptLevel, Window};
use std::{
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[derive(PartialEq, Debug)]
pub struct Target {
    pub path: PathBuf,
    dev: u64,
    ino: u64,
}

impl Target {
    fn inspect(path: &Path, home: &Path) -> Result<Self, String> {
        let changed = "Item changed. Refresh and try again.";
        let data = crate::system::data_dir(home);
        if !path.starts_with(home)
            || path == home
            || path.canonicalize().as_deref().ok() != Some(path)
            || pfadfinder_core::storage::running_inside(path)
            || data.starts_with(path)
            || path.starts_with(&data)
        {
            return Err("This location is protected or has changed.".into());
        }
        let m = path.symlink_metadata().map_err(|_| changed)?;
        if !m.is_file() && !m.is_dir() {
            return Err(changed.into());
        }
        Ok(Self {
            path: path.into(),
            dev: m.dev(),
            ino: m.ino(),
        })
    }
    fn validate(&self, home: &Path) -> Result<(), String> {
        if Self::inspect(&self.path, home)? != *self {
            return Err("Item replaced. Refresh and try again.".into());
        }
        Ok(())
    }
    pub fn execute(self, home: &Path) -> Result<PathBuf, String> {
        self.validate(home)?;
        crate::system::trash(&self.path)?;
        Ok(self.path)
    }
}
impl Browser {
    pub fn confirm_trash(&mut self, path: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        let target = match Target::inspect(&path, &self.home) {
            Ok(t) => t,
            Err(e) => {
                self.notice = e;
                return;
            }
        };
        let detail = format!(
            "{}\n\nFolders will be moved with all their contents. You can restore the item from Trash.",
            path.display()
        );
        let answer = w.prompt(
            PromptLevel::Warning,
            &format!("Move “{}” to Trash?", name(&path)),
            Some(&detail),
            &[
                PromptButton::cancel("Cancel"),
                PromptButton::new("Move to Trash"),
            ],
            cx,
        );
        let jobs = self.jobs.clone();
        cx.spawn(async move |_, _| {
            if matches!(answer.await, Ok(1)) {
                let _ = jobs.send(Request::Trash(target));
            }
        })
        .detach();
    }
    pub fn after_trash(&mut self, path: PathBuf) {
        self.projects.retain(|p| !p.path.starts_with(&path));
        self.history.forget(&path);
        if let Some(items) = &mut self.storage {
            items.retain(|a| !a.path.starts_with(&path))
        }
        if matches!(&self.page,Page::Folder(dir) if dir.starts_with(&path)) {
            self.page = Page::Projects
        }
        self.ready = false;
        self.load();
        self.rebuild();
        self.notice = format!("Moved {} to Trash", name(&path));
        let _ = self.jobs.send(Request::Refresh);
    }
}
#[cfg(test)]
mod tests {
    use super::Target;
    use std::{fs, os::unix::fs::symlink};
    #[test]
    #[ignore = "moves a disposable fixture folder into the Trash"]
    fn trash_fixture() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().canonicalize().unwrap();
        let folder = home.join("Pfadfinder test fixture");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("example.txt"), "test").unwrap();
        Target::inspect(&folder, &home)
            .unwrap()
            .execute(&home)
            .unwrap();
        assert!(!folder.exists());
    }
    #[test]
    fn reject_changed_or_protected_targets() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().canonicalize().unwrap();
        let path = home.join("test folder");
        fs::create_dir(&path).unwrap();
        let target = Target::inspect(&path, &home).unwrap();
        target.validate(&home).unwrap();
        assert!(Target::inspect(&home, &home).is_err());
        fs::rename(&path, home.join("previous")).unwrap();
        fs::write(&path, "new").unwrap();
        assert!(target.validate(&home).is_err());
        symlink(&path, home.join("link")).unwrap();
        assert!(Target::inspect(&home.join("link"), &home).is_err());
    }
}
