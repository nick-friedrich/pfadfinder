#![cfg(not(target_os = "macos"))]
use pfadfinder_core::conversion::convert;
use std::{fs, path::Path, process::Command};

/// Writes a TIFF with a red first page and a blue second page. False without ImageMagick.
fn two_page_tiff(path: &Path) -> bool {
    ["magick", "convert"].iter().any(|program| {
        Command::new(program)
            .args(["-size", "4x4", "xc:red", "xc:blue"])
            .arg(path)
            .status()
            .is_ok_and(|s| s.success())
    })
}

#[test]
fn multi_page_images_convert_their_first_page() {
    let temp = tempfile::tempdir().unwrap();
    // Brackets in the name must not be read as a page selection.
    let src = temp.path().join("scan [1].tiff");
    if !two_page_tiff(&src) {
        eprintln!("Skipped: ImageMagick is not installed");
        return;
    }
    for (format, ext) in [("png", "png"), ("jpeg", "jpg")] {
        let saved = convert(&src, format).unwrap();
        assert_eq!(saved, temp.path().join(format!("scan [1].{ext}")));
        assert!(fs::metadata(&saved).unwrap().len() > 0);
    }
    // Only the source and the two results: no numbered or temporary files.
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 3);
}
