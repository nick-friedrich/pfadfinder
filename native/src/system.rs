//! Desktop integration that differs between macOS and Linux.
use std::{
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

/// Label of the shortcut modifier: Command on macOS, Control elsewhere.
pub const MOD: &str = if cfg!(target_os = "macos") {
    "⌘"
} else {
    "Ctrl+"
};

/// Folder that holds the SQLite catalog.
pub fn data_dir(home: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/de.nick-friedrich.pfadfinder.native")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/share"))
            .join("pfadfinder")
    }
}

/// Opens a file or folder with its default app.
pub fn open(path: &Path) -> std::io::Result<()> {
    if cfg!(target_os = "macos") {
        Command::new("/usr/bin/open").arg(path).spawn().map(drop)
    } else {
        detach(Command::new("xdg-open").arg(path))
    }
}

/// Shows an item in the file manager. Blocks until the file manager answers, so call it off the
/// UI thread.
pub fn reveal(path: &Path) -> std::io::Result<()> {
    if cfg!(target_os = "macos") {
        Command::new("/usr/bin/open")
            .arg("-R")
            .arg(path)
            .spawn()
            .map(drop)
    } else {
        // The FileManager1 interface selects the item in Nautilus, Dolphin, Nemo, Thunar and
        // others. Without it, open the parent folder.
        let shown = Command::new("dbus-send")
            .args([
                "--session",
                "--print-reply",
                "--dest=org.freedesktop.FileManager1",
                "--type=method_call",
                "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1.ShowItems",
            ])
            .arg(format!("array:string:{}", file_uri(path)))
            .arg("string:")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if shown {
            Ok(())
        } else {
            open(path.parent().unwrap_or(path))
        }
    }
}

/// Moves an item to the Trash.
pub fn trash(path: &Path) -> Result<(), String> {
    let output = if cfg!(target_os = "macos") {
        Command::new("/usr/bin/trash").arg(path).output()
    } else {
        // gio ships with GLib on most desktops. trash-cli is the fallback.
        match Command::new("gio").arg("trash").arg(path).output() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Command::new("trash-put").arg(path).output()
            }
            other => other,
        }
    };
    let output = output.map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "Could not move to Trash. Install gio (glib2) or trash-cli.".into()
        } else {
            e.to_string()
        }
    })?;
    if !output.status.success() {
        return Err(format!(
            "Could not move to Trash. {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

/// Starts a program without waiting for it, and reaps it when it exits.
pub fn detach(cmd: &mut Command) -> std::io::Result<()> {
    let mut child: Child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

fn file_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            uri.push(b as char)
        } else {
            uri.push_str(&format!("%{b:02X}"))
        }
    }
    uri
}

#[cfg(test)]
mod tests {
    #[test]
    fn file_uri_escapes() {
        assert_eq!(
            super::file_uri(std::path::Path::new("/tmp/a b/ç,x.rs")),
            "file:///tmp/a%20b/%C3%A7%2Cx.rs"
        );
    }
}
