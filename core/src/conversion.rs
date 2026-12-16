use crate::{Result, err};
use std::path::{Path, PathBuf};
use std::process::Command;
pub fn convert(src: &Path, format: &str) -> Result<PathBuf> {
    let ext = match format {
        "jpeg" => "jpg",
        "png" => "png",
        _ => return Err("Unsupported format".into()),
    };
    let dir = src.parent().ok_or("Missing directory")?;
    let mut tmp = tempfile::Builder::new()
        .suffix(&format!(".{ext}"))
        .tempfile_in(dir)
        .map_err(err)?;
    let output = image_command(src, tmp.path(), format)
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound && cfg!(not(target_os = "macos")) {
                "Could not convert this image. Install ImageMagick.".into()
            } else {
                err(e)
            }
        })?;
    if !output.status.success() || tmp.path().metadata().map_err(err)?.len() == 0 {
        return Err("Could not convert this image".into());
    }
    let stem = src.file_stem().unwrap().to_string_lossy();
    for i in 1..10000 {
        let name = if i == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} {i}.{ext}")
        };
        let dest = dir.join(name);
        match tmp.persist_noclobber(&dest) {
            Ok(_) => return Ok(dest),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => tmp = e.file,
            Err(e) => return Err(err(e)),
        }
    }
    Err("Too many existing copies".into())
}

#[cfg(target_os = "macos")]
fn image_command(src: &Path, dest: &Path, format: &str) -> Command {
    let mut cmd = Command::new("/usr/bin/sips");
    cmd.args(["-s", "format", format])
        .arg(src)
        .arg("--out")
        .arg(dest);
    cmd
}

/// ImageMagick picks the output format from the destination's extension.
#[cfg(not(target_os = "macos"))]
fn image_command(src: &Path, dest: &Path, _format: &str) -> Command {
    let mut cmd = Command::new("magick");
    cmd.arg(src).arg(dest);
    cmd
}
