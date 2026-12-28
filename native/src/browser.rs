use crate::worker::{self, Request, Update};
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};
use pfadfinder_core::{
    files::{Entry, GENERATION},
    projects::Project,
    search,
    storage::Artifact,
};
use std::{path::PathBuf, sync::atomic::Ordering};

#[derive(Clone, PartialEq)]
pub enum Page {
    Projects,
    Folder(PathBuf),
    Storage,
}
#[derive(Clone)]
pub struct Row {
    pub name: String,
    pub path: PathBuf,
    pub subtitle: String,
    pub detail: String,
    pub folder: bool,
    pub image: bool,
    pub bytes: u64,
}
pub fn bytes(n: u64) -> String {
    let mut v = n as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if v < 1000. {
            return if unit == "B" {
                format!("{n} B")
            } else {
                format!("{v:.1} {unit}")
            };
        }
        v /= 1000.;
    }
    format!("{v:.1} PB")
}
pub fn name(path: &std::path::Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
pub struct Browser {
    pub home: PathBuf,
    pub settings: crate::settings::Settings,
    pub page: Page,
    pub rows: Vec<Row>,
    pub selected: usize,
    pub input: Entity<InputState>,
    pub scroll: UniformListScrollHandle,
    pub notice: String,
    pub projects: Vec<Project>,
    pub storage: Option<Vec<Artifact>>,
    pub ready: bool,
    pub commands: bool,
    pub palette: crate::palette::Palette,
    pub history: crate::history::History,
    pub jobs: tokio::sync::mpsc::UnboundedSender<Request>,
    query: String,
    entries: Vec<Entry>,
    deep: bool,
    epoch: u64,
}
impl Browser {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let home = std::env::home_dir().expect("Home directory");
        let (jobs, mut updates) = worker::start(home.clone());
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search this view…"));
        cx.subscribe_in(&input, window, |this, field, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.query = field.read(cx).value().to_string();
                if !this.commands
                    && matches!(this.page, Page::Folder(_))
                    && this.deep != !this.query.is_empty()
                {
                    this.load()
                }
                this.rebuild();
                cx.notify();
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            while let Some(change) = updates.recv().await {
                if this
                    .update(cx, |b, cx| {
                        b.update(change);
                        cx.notify()
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        jobs.send(Request::Refresh).ok();
        input.update(cx, |s, cx| s.focus(window, cx));
        Self {
            settings: crate::settings::Settings::new(&home, cx),
            home,
            page: Page::Projects,
            rows: vec![],
            selected: 0,
            input,
            scroll: UniformListScrollHandle::new(),
            notice: "Discovering projects…".into(),
            projects: vec![],
            storage: None,
            ready: false,
            commands: false,
            palette: crate::palette::Palette::new(window, cx),
            history: Default::default(),
            jobs,
            query: String::new(),
            entries: vec![],
            deep: false,
            epoch: 0,
        }
    }
    fn update(&mut self, change: Update) {
        match change {
            Update::Apps(t, e) => {
                self.settings.restore(&t, &e);
                return;
            }
            Update::Folder(folder) => {
                self.settings.folder = folder;
                return;
            }
            Update::Hits(q, hits) => {
                if self.commands && q == self.palette.query {
                    self.palette.hits = hits;
                }
                return;
            }
            Update::Projects(items, ready) => {
                if ready && self.commands && !self.palette.query.is_empty() {
                    let _ = self.jobs.send(Request::Search(self.palette.query.clone()));
                }
                self.projects = items;
                self.ready = ready;
                if ready {
                    self.storage = None;
                    if self.page == Page::Storage {
                        self.load()
                    } else if self.page == Page::Projects {
                        self.notice = "Catalog up to date".into()
                    }
                }
                if self.page != Page::Projects {
                    return;
                }
            }
            Update::Files(entries, id, skip) if id == self.epoch => {
                self.entries = entries;
                self.notice = if skip > 0 {
                    format!("{skip} skipped")
                } else {
                    "Local files".into()
                };
            }
            Update::Files(..) => return,
            Update::Storage(items) => {
                self.storage = Some(items);
                if self.page != Page::Storage {
                    return;
                }
                self.notice = "Logical file sizes".into()
            }
            Update::Trashed(path) => {
                self.after_trash(path);
                return;
            }
            Update::Saved(p) => {
                if matches!(self.page, Page::Folder(_)) {
                    self.load()
                }
                self.notice = format!("Saved {}", name(&p));
                return;
            }
            Update::Error(e) => {
                self.notice = e;
                return;
            }
        }
        // A background refresh must not redirect an open palette to another item.
        let target = self
            .rows
            .get(self.selected)
            .filter(|_| self.commands)
            .map(|r| r.path.clone());
        self.rebuild();
        if let Some(path) = target {
            self.selected = self
                .rows
                .iter()
                .position(|r| r.path == path)
                .unwrap_or(self.rows.len());
            if self.selected < self.rows.len() {
                self.scroll
                    .scroll_to_item(self.selected, ScrollStrategy::Nearest);
            }
        }
    }
    pub(super) fn load(&mut self) {
        self.epoch = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
        match &self.page {
            Page::Folder(path) => {
                self.entries.clear();
                self.deep = !self.query.is_empty();
                self.notice = if self.deep {
                    "Searching subfolders…"
                } else {
                    "Reading folder…"
                }
                .into();
                self.jobs
                    .send(Request::Browse(path.clone(), self.deep, self.epoch))
                    .ok();
            }
            Page::Storage => {
                if self.ready && self.storage.is_none() {
                    self.notice = "Measuring folders…".into();
                    self.jobs.send(Request::Storage).ok();
                } else {
                    self.notice = if self.ready {
                        "Logical file sizes"
                    } else {
                        "Discovering projects…"
                    }
                    .into()
                }
            }
            Page::Projects => {
                self.notice = if self.ready {
                    "Catalog up to date"
                } else {
                    "Discovering projects…"
                }
                .into()
            }
        }
    }
    pub fn rebuild(&mut self) {
        let q = self.query.to_lowercase();
        self.rows = match &self.page {
            Page::Projects => self
                .projects
                .iter()
                .map(|p| Row {
                    name: name(&p.path),
                    path: p.path.clone(),
                    subtitle: p.stack.clone(),
                    detail: p.git.clone(),
                    folder: true,
                    image: false,
                    bytes: 0,
                })
                .collect(),
            Page::Storage => self
                .storage
                .iter()
                .flatten()
                .map(|a| Row {
                    name: if a.kind == "DerivedData" {
                        name(&a.path)
                    } else {
                        name(a.path.parent().unwrap())
                    },
                    path: a.path.clone(),
                    subtitle: a.kind.clone(),
                    detail: bytes(a.bytes),
                    folder: true,
                    image: false,
                    bytes: a.bytes,
                })
                .collect(),
            Page::Folder(root) => {
                let filtered;
                let entries = if q.is_empty() {
                    &self.entries
                } else {
                    filtered = search::filter_page(&self.entries, &q, "all", 0, usize::MAX);
                    &filtered
                };
                entries
                    .iter()
                    .map(|e| {
                        let path = root.join(&e.path);
                        Row {
                            name: name(&path),
                            path,
                            subtitle: if e.folder != 0 {
                                "Folder".into()
                            } else {
                                e.path
                                    .rsplit_once('.')
                                    .map(|(_, x)| x.to_uppercase())
                                    .unwrap_or("File".into())
                            },
                            detail: if e.folder != 0 {
                                String::new()
                            } else {
                                bytes(e.bytes as u64)
                            },
                            folder: e.folder != 0,
                            image: e.image != 0,
                            bytes: e.bytes as u64,
                        }
                    })
                    .collect()
            }
        };
        if !q.is_empty() && !matches!(self.page, Page::Folder(_)) {
            self.rows.retain(|r| {
                search::rank(&r.path.to_string_lossy(), &q).is_some()
                    || search::score(&r.subtitle.to_lowercase(), &q).is_some()
            });
            self.rows
                .sort_by_cached_key(|r| std::cmp::Reverse(search::rank(&r.name, &q)));
        }
        self.selected = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }
    pub fn go(&mut self, page: Page, w: &mut Window, cx: &mut Context<Self>) {
        self.history.visit(&self.page, &page);
        self.show_page(page, w, cx)
    }
    fn show_page(&mut self, page: Page, w: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        self.commands = false;
        self.query.clear();
        self.input.update(cx, |s, cx| {
            s.set_value("", w, cx);
            s.focus(w, cx)
        });
        self.load();
        self.rebuild();
        cx.notify()
    }
    pub fn navigate(
        &mut self,
        direction: NavigationDirection,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(page) = self.history.step(&self.page, direction) {
            self.show_page(page, w, cx)
        }
    }
    /// Shows an item in the file manager from the worker, so a slow reply can't freeze the window.
    pub fn reveal(&mut self, path: PathBuf) {
        if self.jobs.send(Request::Reveal(path)).is_err() {
            self.notice = "File manager unavailable".into()
        }
    }
    pub fn act(&mut self, cmd: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.commands = false;
        let Some(row) = self.rows.get(self.selected).cloned() else {
            return;
        };
        match cmd {
            "Open" if row.folder => {
                if self.page == Page::Projects {
                    self.jobs.send(Request::Visit(row.path.clone())).ok();
                    if let Some(i) = self.projects.iter().position(|p| p.path == row.path) {
                        let p = self.projects.remove(i);
                        self.projects.insert(0, p)
                    }
                }
                self.go(Page::Folder(row.path), w, cx);
                return;
            }
            "Move to Trash" => self.confirm_trash(row.path, w, cx),
            "Copy path" => {
                cx.write_to_clipboard(ClipboardItem::new_string(row.path.display().to_string()));
                self.notice = "Path copied".into()
            }
            "Save PNG" | "Save JPEG" => {
                self.jobs
                    .send(Request::Convert(
                        row.path,
                        if cmd == "Save PNG" { "png" } else { "jpeg" },
                    ))
                    .ok();
                self.notice = "Converting…".into()
            }
            "Terminal" | "Editor" => {
                let name = if cmd == "Terminal" {
                    self.settings.terminal
                } else {
                    self.settings.editor
                };
                if self
                    .jobs
                    .send(Request::Launch(name, row.path, row.folder))
                    .is_err()
                {
                    self.notice = "App launcher unavailable".into()
                }
            }
            "Reveal" => self.reveal(row.path),
            _ => {
                if let Err(e) = crate::system::open(&row.path) {
                    self.notice = e.to_string()
                }
            }
        }
        cx.notify()
    }
    pub fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        // Command on macOS, Control on Linux.
        let primary = k.modifiers.secondary(cx);
        if self.settings.visible || (primary && k.key == ",") {
            match (primary, k.key.as_str()) {
                (true, "q") => cx.quit(),
                (true, ",") | (_, "escape" | "enter") => self.toggle_settings(w, cx),
                _ => {}
            }
            cx.stop_propagation();
            return;
        }
        if self.commands && !primary {
            match k.key.as_str() {
                "escape" => self.toggle_palette(w, cx),
                "down" => {
                    self.palette.index =
                        (self.palette.index + 1).min(self.choices().len().saturating_sub(1))
                }
                "up" => self.palette.index = self.palette.index.saturating_sub(1),
                "enter" => self.choose(self.palette.index, w, cx),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        match (primary, k.key.as_str()) {
            (true, "backspace" | "delete") if !self.commands && self.query.is_empty() => {
                self.act("Move to Trash", w, cx)
            }
            (true, "q") => cx.quit(),
            (true, "f") => {
                self.commands = false;
                self.input.update(cx, |s, cx| s.focus(w, cx))
            }
            (true, "k") => self.toggle_palette(w, cx),
            (true, "r") => {
                self.ready = false;
                self.notice = "Refreshing…".into();
                self.jobs.send(Request::Refresh).ok();
                if matches!(self.page, Page::Folder(_)) {
                    self.load();
                    self.rebuild()
                }
            }
            (true, "[") => self.navigate(NavigationDirection::Back, w, cx),
            (true, "]") => self.navigate(NavigationDirection::Forward, w, cx),

            (_, "escape") => self.go(self.page.clone(), w, cx),
            (_, "enter") => self.act("Open", w, cx),
            (_, "down" | "up") if !self.rows.is_empty() => {
                self.selected = if k.key == "up" {
                    self.selected.saturating_sub(1)
                } else {
                    (self.selected + 1).min(self.rows.len() - 1)
                };
                self.scroll
                    .scroll_to_item(self.selected, ScrollStrategy::Nearest)
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify()
    }
}
