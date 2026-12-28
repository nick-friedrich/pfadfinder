use crate::{Result, err};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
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
    let output = run_converter(src, tmp.path(), format).map_err(|e| {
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
fn run_converter(src: &Path, dest: &Path, format: &str) -> std::io::Result<Output> {
    Command::new("/usr/bin/sips")
        .args(["-s", "format", format])
        .arg(src)
        .arg("--out")
        .arg(dest)
        .output()
}

/// ImageMagick picks the output format from the destination's extension.
#[cfg(not(target_os = "macos"))]
fn run_converter(src: &Path, dest: &Path, _format: &str) -> std::io::Result<Output> {
    // Only the first page or frame. For several, ImageMagick writes numbered files next to
    // `dest` instead of `dest` itself.
    let mut first = src.as_os_str().to_owned();
    first.push("[0]");
    // ImageMagick 6, still packaged by some distributions, only has `convert`.
    match Command::new("magick").arg(&first).arg(dest).output() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Command::new("convert").arg(&first).arg(dest).output()
        }
        other => other,
    }
}
