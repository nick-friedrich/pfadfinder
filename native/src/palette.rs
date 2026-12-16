use crate::{
    browser::{Browser, Page, name},
    view::*,
    worker::Request,
};
use gpui::{prelude::*, *};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_kit_assets::IconName as I;
use std::path::PathBuf;

pub struct Palette {
    field: Entity<InputState>,
    pub query: String,
    pub index: usize,
    pub hits: Vec<(String, bool, bool)>,
}
impl Palette {
    pub fn new(w: &mut Window, cx: &mut Context<Browser>) -> Self {
        let field =
            cx.new(|cx| InputState::new(w, cx).placeholder("Find a command, project or file…"));
        cx.subscribe_in(&field, w, |b, field, e: &InputEvent, _, cx| {
            if matches!(e, InputEvent::Change) && b.commands {
                let p = &mut b.palette;
                p.query = field.read(cx).value().trim().to_lowercase();
                p.index = 0;
                p.hits.clear();
                if !p.query.is_empty() {
                    let _ = b.jobs.send(Request::Search(p.query.clone()));
                }
                cx.notify()
            }
        })
        .detach();
        Self {
            field,
            query: String::new(),
            index: 0,
            hits: vec![],
        }
    }
}
pub enum Choice {
    Action(&'static str, I),
    Path(PathBuf, bool, bool),
}
impl Browser {
    pub fn toggle_palette(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.commands = !self.commands;
        self.palette.index = 0;
        self.palette.query.clear();
        self.palette.hits.clear();
        if self.commands {
            self.palette.field.update(cx, |s, cx| {
                s.set_value("", w, cx);
                s.focus(w, cx)
            });
        } else {
            self.input.update(cx, |s, cx| s.focus(w, cx))
        }
        cx.notify()
    }
    pub fn choices(&self) -> Vec<Choice> {
        let mut actions = if self.rows.get(self.selected).is_some() {
            self.actions()
        } else {
            vec![]
        };
        actions.extend([
            ("Settings", I::Settings),
            ("Projects", I::FolderGit),
            ("Developer storage", I::HardDrive),
        ]);
        actions
            .into_iter()
            .filter(|(label, _)| {
                pfadfinder_core::search::score(
                    &format!("{} {}", label, self.action_title(label)).to_lowercase(),
                    &self.palette.query,
                )
                .is_some()
            })
            .map(|(label, i)| Choice::Action(label, i))
            .chain(
                self.palette
                    .hits
                    .iter()
                    .map(|(p, d, r)| Choice::Path(p.into(), *d, *r)),
            )
            .take(10)
            .collect()
    }
    pub fn choose(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(choice) = self.choices().into_iter().nth(index) else {
            return;
        };
        self.toggle_palette(w, cx);
        match choice {
            Choice::Action("Settings", _) => self.toggle_settings(w, cx),
            Choice::Action("Projects", _) => self.go(Page::Projects, w, cx),
            Choice::Action("Developer storage", _) => self.go(Page::Storage, w, cx),
            Choice::Action(label, _) => self.act(label, w, cx),
            Choice::Path(path, true, project) => {
                if project {
                    let _ = self.jobs.send(Request::Visit(path.clone()));
                    if let Some(i) = self.projects.iter().position(|p| p.path == path) {
                        let p = self.projects.remove(i);
                        self.projects.insert(0, p)
                    }
                }
                self.go(Page::Folder(path), w, cx)
            }
            Choice::Path(path, false, _) => {
                if let Err(e) = crate::system::reveal(&path) {
                    self.notice = e.to_string()
                }
            }
        }
    }
    pub fn palette_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let choices = self.choices();
        let mut panel = v()
            .w(px(530.))
            .p_2()
            .rounded(px(14.))
            .bg(rgb(SIDE))
            .border_1()
            .border_color(rgb(0x42474d))
            .shadow_2xl()
            .child(
                h().gap_3()
                    .px_3()
                    .mb_2()
                    .h(px(46.))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(icon(I::Search, MINT, 18.))
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.palette.field).appearance(false)),
                    )
                    .child(caption("ESC")),
            );
        if choices.is_empty() {
            panel = panel.child(caption("No matches").p_4())
        }
        for (index, choice) in choices.into_iter().enumerate() {
            let (title, glyph, hint) = match choice {
                Choice::Action(t, i) => (
                    self.action_title(t).to_string(),
                    i,
                    if t == "Settings" {
                        format!("{},", crate::system::MOD)
                    } else if matches!(t, "Projects" | "Developer storage") {
                        "Go to".into()
                    } else {
                        self.rows
                            .get(self.selected)
                            .map(|r| r.name.clone())
                            .unwrap_or_default()
                    },
                ),
                Choice::Path(path, folder, project) => (
                    name(&path),
                    if project {
                        I::FolderGit
                    } else if folder {
                        I::Folder
                    } else {
                        I::FileText
                    },
                    path.parent()
                        .map(|p| {
                            p.strip_prefix(&self.home)
                                .unwrap_or(p)
                                .display()
                                .to_string()
                        })
                        .unwrap_or_default(),
                ),
            };
            let active = index == self.palette.index;
            panel = panel.child(
                h().id(("choice", index))
                    .gap_3()
                    .px_3()
                    .h(px(38.))
                    .rounded_md()
                    .cursor_pointer()
                    .when(active, |d| d.bg(rgb(0x254039)))
                    .hover(|d| d.bg(rgb(LINE)))
                    .child(icon(glyph, if active { MINT } else { DIM }, 16.))
                    .child(div().max_w(px(220.)).truncate().child(title))
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_right()
                            .text_color(rgb(DIM))
                            .text_size(px(11.))
                            .child(hint),
                    )
                    .when(active, |d| d.child("↵"))
                    .on_click(cx.listener(move |b, _, w, cx| b.choose(index, w, cx))),
            );
        }
        div()
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(68.))
            .bg(rgba(0x00000077))
            .occlude()
            .child(panel.on_mouse_down_out(cx.listener(|b, _, w, cx| b.toggle_palette(w, cx))))
    }
}
