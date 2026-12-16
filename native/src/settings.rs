use crate::{browser::Browser, view::*, worker::Request};
use gpui::{prelude::*, *};
use gpui_kit_assets::IconName as I;
use std::{
    path::{Path, PathBuf},
    process::Command,
};

#[cfg(target_os = "macos")]
const TERMINALS: &[&str] = &[
    "Terminal",
    "Ghostty",
    "iTerm",
    "Alacritty",
    "kitty",
    "Warp",
    "WezTerm",
];
#[cfg(target_os = "macos")]
const EDITORS: &[&str] = &[
    "VS Code",
    "Zed",
    "Cursor",
    "Sublime Text",
    "Windsurf",
    "Xcode",
    "Nova",
    "PhpStorm",
    "RustRover",
    "WebStorm",
    "BBEdit",
    "TextEdit",
];

#[cfg(not(target_os = "macos"))]
const TERMINALS: &[&str] = &[
    "Ghostty",
    "Alacritty",
    "kitty",
    "WezTerm",
    "Konsole",
    "GNOME Terminal",
    "Ptyxis",
    "foot",
    "xterm",
];
#[cfg(not(target_os = "macos"))]
const EDITORS: &[&str] = &[
    "VS Code",
    "Zed",
    "Cursor",
    "Sublime Text",
    "Windsurf",
    "PhpStorm",
    "RustRover",
    "WebStorm",
    "Kate",
    "GNOME Text Editor",
];

#[cfg(target_os = "macos")]
fn app(name: &str, home: &Path) -> Option<PathBuf> {
    let bundle = format!(
        "{}.app",
        match name {
            "VS Code" => "Visual Studio Code",
            other => other,
        }
    );
    [
        PathBuf::from("/Applications"),
        home.join("Applications"),
        "/System/Applications/Utilities".into(),
        "/System/Applications".into(),
    ]
    .into_iter()
    .map(|dir| dir.join(&bundle))
    .find(|p| p.join("Contents/Info.plist").is_file())
}

/// Executable names to look for in PATH, most common first.
#[cfg(not(target_os = "macos"))]
fn executables(name: &str) -> &'static [&'static str] {
    match name {
        "Ghostty" => &["ghostty"],
        "Alacritty" => &["alacritty"],
        "kitty" => &["kitty"],
        "WezTerm" => &["wezterm"],
        "Konsole" => &["konsole"],
        "GNOME Terminal" => &["gnome-terminal"],
        "Ptyxis" => &["ptyxis"],
        "foot" => &["foot"],
        "xterm" => &["xterm"],
        "VS Code" => &["code", "code-oss", "codium", "vscodium"],
        "Zed" => &["zeditor", "zed", "zedit"],
        "Cursor" => &["cursor"],
        "Sublime Text" => &["subl"],
        "Windsurf" => &["windsurf"],
        "PhpStorm" => &["phpstorm", "phpstorm.sh"],
        "RustRover" => &["rustrover", "rustrover.sh"],
        "WebStorm" => &["webstorm", "webstorm.sh"],
        "Kate" => &["kate"],
        "GNOME Text Editor" => &["gnome-text-editor"],
        _ => &[],
    }
}

#[cfg(not(target_os = "macos"))]
fn app(name: &str, home: &Path) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = std::env::split_paths(&path)
        .chain([home.join(".local/bin")])
        .collect();
    executables(name).iter().find_map(|exe| {
        dirs.iter().map(|dir| dir.join(exe)).find(|p| {
            p.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}

pub struct Settings {
    pub visible: bool,
    pub focus: FocusHandle,
    pub terminal: &'static str,
    pub editor: &'static str,
    /// Where projects are discovered; `None` scans the default roots in the home folder.
    pub folder: Option<PathBuf>,
    terminals: Vec<&'static str>,
    editors: Vec<&'static str>,
}
impl Settings {
    pub fn new(home: &Path, cx: &mut App) -> Self {
        let installed = |names: &[&'static str]| {
            names
                .iter()
                .copied()
                .filter(|name| app(name, home).is_some())
                .collect::<Vec<_>>()
        };
        let terminals = installed(TERMINALS);
        let editors = installed(EDITORS);
        Self {
            focus: cx.focus_handle(),
            visible: false,
            folder: None,
            terminal: terminals.first().copied().unwrap_or(TERMINALS[0]),
            editor: editors.first().copied().unwrap_or("VS Code"),
            terminals,
            editors,
        }
    }
    pub fn restore(&mut self, terminal: &str, editor: &str) {
        if let Some(t) = self.terminals.iter().find(|t| **t == terminal) {
            self.terminal = t
        }
        if let Some(e) = self.editors.iter().find(|e| **e == editor) {
            self.editor = e
        }
    }
}

#[cfg(target_os = "macos")]
fn launch_command(name: &str, bundle: &Path, target: &Path, folder: bool) -> Command {
    let mut cmd = Command::new("/usr/bin/open");
    let dir = if folder {
        target
    } else {
        target.parent().unwrap_or(target)
    };
    match name {
        "Alacritty" | "kitty" | "WezTerm" => {
            cmd.arg("-na").arg(bundle).arg("--args");
            if name == "WezTerm" {
                cmd.args(["start", "--cwd"]);
            } else {
                cmd.arg(if name == "kitty" {
                    "--directory"
                } else {
                    "--working-directory"
                });
            }
            cmd.arg(dir);
        }
        _ => {
            cmd.arg("-a").arg(bundle).arg(if TERMINALS.contains(&name) {
                dir
            } else {
                target
            });
        }
    }
    cmd
}

/// Runs the executable directly. Terminals start in the folder; editors receive the target.
#[cfg(not(target_os = "macos"))]
fn launch_command(name: &str, exe: &Path, target: &Path, folder: bool) -> Command {
    let mut cmd = Command::new(exe);
    let dir = if folder {
        target
    } else {
        target.parent().unwrap_or(target)
    };
    if !TERMINALS.contains(&name) {
        cmd.arg(target);
        return cmd;
    }
    cmd.current_dir(dir);
    match name {
        "Ghostty" | "foot" => {
            let mut arg = std::ffi::OsString::from("--working-directory=");
            arg.push(dir);
            cmd.arg(arg);
        }
        "WezTerm" => {
            cmd.args(["start", "--cwd"]).arg(dir);
        }
        "kitty" => {
            cmd.arg("--directory").arg(dir);
        }
        "Konsole" => {
            cmd.arg("--workdir").arg(dir);
        }
        "Alacritty" | "GNOME Terminal" | "Ptyxis" => {
            if name == "Ptyxis" {
                cmd.arg("--new-window");
            }
            cmd.arg("--working-directory").arg(dir);
        }
        _ => {}
    }
    cmd
}

#[cfg(target_os = "macos")]
pub fn launch(name: &str, home: &Path, path: &Path, folder: bool) -> Result<(), String> {
    let bundle = app(name, home)
        .ok_or_else(|| format!("{name} unavailable. Choose another app in Settings."))?;
    let result = launch_command(name, &bundle, path, folder)
        .output()
        .map_err(|e| e.to_string())?;
    if result.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Could not open {name}. {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ))
    }
}

#[cfg(not(target_os = "macos"))]
pub fn launch(name: &str, home: &Path, path: &Path, folder: bool) -> Result<(), String> {
    let exe = app(name, home)
        .ok_or_else(|| format!("{name} unavailable. Choose another app in Settings."))?;
    crate::system::detach(&mut launch_command(name, &exe, path, folder))
        .map_err(|e| format!("Could not open {name}. {e}"))
}
impl Browser {
    fn choose_projects_folder(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Use as projects folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picked.await;
            this.update(cx, |b, cx| {
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            b.set_projects_folder(Some(path))
                        }
                    }
                    Ok(Ok(None)) | Err(_) => {}
                    Ok(Err(e)) => b.notice = format!("Could not open the folder picker. {e}"),
                }
                cx.notify()
            })
            .ok();
        })
        .detach();
    }
    fn set_projects_folder(&mut self, path: Option<PathBuf>) {
        if path == self.settings.folder {
            return;
        }
        self.settings.folder = path.clone();
        self.notice = "Discovering projects…".into();
        if self.jobs.send(Request::SetFolder(path)).is_err() {
            self.notice = "Could not save the projects folder".into()
        }
    }
    fn folder_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (path, hint) = match &self.settings.folder {
            Some(folder) => (
                match folder.strip_prefix(&self.home) {
                    Ok(rest) => format!("~/{}", rest.display()),
                    Err(_) => folder.display().to_string(),
                },
                "Only this folder and its subfolders are scanned.".to_owned(),
            ),
            None => (
                "Automatic".to_owned(),
                format!(
                    "Scans {} in your home folder.",
                    pfadfinder_core::projects::DEFAULT_ROOTS
                        .map(|r| format!("~/{r}"))
                        .join(", ")
                ),
            ),
        };
        let button = |id: &'static str, label: &'static str| {
            h().id(id)
                .h(px(32.))
                .px_3()
                .rounded_md()
                .cursor_pointer()
                .bg(rgb(LINE))
                .hover(|d| d.bg(rgb(0x374443)))
                .child(label)
        };
        v().gap_2()
            .child(
                h().mt_2()
                    .gap_2()
                    .child(icon(I::FolderGit, DIM, 16.))
                    .child("Projects folder"),
            )
            .child(
                h().gap_2()
                    .child(
                        h().flex_1()
                            .min_w_0()
                            .h(px(32.))
                            .px_3()
                            .rounded_md()
                            .bg(rgb(0x254039))
                            .text_color(rgb(MINT))
                            .overflow_hidden()
                            .child(div().truncate().child(path)),
                    )
                    .child(
                        button("choose-folder", "Choose…")
                            .on_click(cx.listener(|b, _, _, cx| b.choose_projects_folder(cx))),
                    )
                    .when(self.settings.folder.is_some(), |d| {
                        d.child(
                            button("automatic-folder", "Automatic").on_click(cx.listener(
                                |b, _, _, cx| {
                                    b.set_projects_folder(None);
                                    cx.notify()
                                },
                            )),
                        )
                    }),
            )
            .child(div().text_color(rgb(DIM)).text_size(px(12.)).child(hint))
    }
    pub fn toggle_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.commands {
            self.toggle_palette(w, cx)
        }
        self.settings.visible = !self.settings.visible;
        if self.settings.visible {
            w.focus(&self.settings.focus, cx)
        } else {
            self.input.update(cx, |s, cx| s.focus(w, cx))
        }
        cx.notify()
    }
    pub fn settings_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut panel = v()
            .w(px(490.))
            .p_5()
            .gap_3()
            .rounded(px(14.))
            .bg(rgb(SIDE))
            .border_1()
            .border_color(rgb(0x42474d))
            .shadow_2xl()
            .child(
                h().gap_2()
                    .child(icon(I::Settings, MINT, 18.))
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Settings"),
                    )
                    .child(div().flex_1())
                    .child(
                        h().id("done")
                            .cursor_pointer()
                            .rounded_md()
                            .px_3()
                            .py_1()
                            .bg(rgb(0x254039))
                            .text_color(rgb(MINT))
                            .child("Done")
                            .on_click(cx.listener(|b, _, w, cx| b.toggle_settings(w, cx))),
                    ),
            );
        for (label, glyph, apps, selected) in [
            (
                "Terminal",
                I::SquareTerminal,
                &self.settings.terminals,
                self.settings.terminal,
            ),
            (
                "Code editor",
                I::CodeXml,
                &self.settings.editors,
                self.settings.editor,
            ),
        ] {
            let mut choices = h().flex_wrap().gap_2();
            for &name in apps {
                let active = name == selected;
                choices = choices.child(
                    h().id(name)
                        .gap_1()
                        .h(px(32.))
                        .px_3()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgb(if active { 0x254039 } else { LINE }))
                        .text_color(rgb(if active { MINT } else { TEXT }))
                        .hover(|d| d.bg(rgb(0x374443)))
                        .when(active, |d| d.child(icon(I::Check, MINT, 14.)))
                        .child(name)
                        .on_click(cx.listener(move |b, _, _, cx| {
                            if label == "Terminal" {
                                b.settings.terminal = name
                            } else {
                                b.settings.editor = name
                            }
                            if b.jobs
                                .send(Request::SaveApps(b.settings.terminal, b.settings.editor))
                                .is_err()
                            {
                                b.notice = "Could not save preferences".into()
                            }
                            cx.notify()
                        })),
                );
            }
            panel = panel
                .child(h().mt_2().gap_2().child(icon(glyph, DIM, 16.)).child(label))
                .child(choices);
        }
        panel = panel
            .child(div().mt_2().text_color(rgb(DIM)).text_size(px(12.)).child(
                "Apps apply to the inspector and quick actions. Changes save automatically.",
            ))
            .child(self.folder_section(cx));
        div()
            .track_focus(&self.settings.focus)
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_center()
            .bg(rgba(0x00000077))
            .occlude()
            .child(panel.on_mouse_down_out(cx.listener(|b, _, w, cx| b.toggle_settings(w, cx))))
    }
}

#[cfg(test)]
mod tests {
    use super::{EDITORS, Path, TERMINALS, launch_command};
    #[cfg(target_os = "macos")]
    #[test]
    fn target_paths() {
        let file = Path::new("/tmp/a b/main.rs");
        for name in TERMINALS.iter().chain(EDITORS) {
            let cmd = launch_command(name, Path::new("/Applications/Test.app"), file, false);
            assert_eq!(
                cmd.get_args().last().unwrap(),
                if TERMINALS.contains(name) {
                    file.parent().unwrap()
                } else {
                    file
                }
            );
            let cmd = launch_command(name, Path::new("/Applications/Test.app"), file, true);
            assert_eq!(cmd.get_args().last().unwrap(), file);
        }
    }
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn linux_target_paths() {
        let file = Path::new("/tmp/a b/main.rs");
        let dir = file.parent().unwrap();
        for name in TERMINALS {
            for (folder, expected) in [(false, dir), (true, file)] {
                let cmd = launch_command(name, Path::new("/usr/bin/test"), file, folder);
                assert_eq!(cmd.get_current_dir(), Some(expected), "{name}");
            }
        }
        for name in EDITORS {
            let cmd = launch_command(name, Path::new("/usr/bin/test"), file, false);
            assert_eq!(cmd.get_args().last().unwrap(), file, "{name}");
        }
    }
}
