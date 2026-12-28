use crate::browser::{Browser, Page, Row, bytes, name};
use gpui::{prelude::*, *};
use gpui_component::{TitleBar, input::Input};
use gpui_kit_assets::IconName as I;
pub(super) const BASE: u32 = 0x141619;
pub(super) const SIDE: u32 = 0x1b1e22;
pub(super) const LINE: u32 = 0x2d3036;
pub(super) const TEXT: u32 = 0xf0f1f5;
pub(super) const DIM: u32 = 0x9ca5b3;
pub(super) const MINT: u32 = 0x7ae1bd;
pub(super) fn h() -> Div {
    div().flex().flex_row().items_center()
}
/// A strip at the top of the window that moves it.
///
/// macOS handles the drag and draws the window buttons. On Linux the app does both: `buttons` adds
/// minimize, maximize and close, unless the compositor already draws a title bar.
fn titlebar(id: &'static str, height: Pixels, buttons: bool, content: Div) -> Div {
    let strip = div().flex_shrink_0();
    if cfg!(target_os = "macos") {
        strip.child(
            div()
                .h(height)
                .window_control_area(WindowControlArea::Drag)
                .child(content),
        )
    } else {
        strip.child(
            div().id(id).child(
                TitleBar::new()
                    .window_controls(buttons)
                    .h(height)
                    .p_0()
                    .border_0()
                    .bg(transparent_black())
                    .child(content),
            ),
        )
    }
}
pub(super) fn v() -> Div {
    div().flex().flex_col()
}
pub(super) fn icon(i: I, c: u32, s: f32) -> Svg {
    svg().path(i.path()).size(px(s)).text_color(rgb(c))
}
pub(super) fn caption(t: &str) -> Div {
    div()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(DIM))
        .child(t.to_owned())
}
fn style(row: &Row, project: bool) -> (I, u32) {
    if row.image {
        return (I::FileImage, 0xef9baa);
    }
    if !project {
        return if row.folder {
            (I::Folder, 0x83b4f9)
        } else {
            (I::FileText, 0xb6abef)
        };
    }
    let kind = row.subtitle.as_str();
    if kind.contains("Rust") {
        (I::Package, 0xfca77e)
    } else if kind.contains("Xcode") || kind.contains("Swift") {
        (I::Layers, 0x90b9ff)
    } else if kind.contains("Node") {
        (I::CodeXml, MINT)
    } else if kind.contains("Go") {
        (I::FileCode, 0x7cd9ed)
    } else if kind.contains("Python") {
        (I::Terminal, 0xf4cb76)
    } else {
        (I::FolderGit, 0xbdabfb)
    }
}
const FAVORITES: [(&str, &str, I); 7] = [
    ("Home", "", I::House),
    ("Desktop", "Desktop", I::Monitor),
    ("Downloads", "Downloads", I::Download),
    ("Documents", "Documents", I::FileText),
    ("Pictures", "Pictures", I::FileImage),
    ("projects", "projects", I::Folder),
    ("dev", "dev", I::Folder),
];

impl Browser {
    fn nav(
        &self,
        label: impl Into<SharedString>,
        i: I,
        page: Page,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let label = label.into();
        let active = self.page == page;
        h().id(label.clone())
            .rounded(px(7.))
            .h(px(35.))
            .px_3()
            .gap_3()
            .cursor_pointer()
            .when(active, |d| d.bg(rgb(0x263e39)))
            .hover(|d| d.bg(rgb(0x30373a)))
            .child(icon(i, if active { MINT } else { DIM }, 16.))
            .text_color(rgb(if active { MINT } else { 0xd6d9df }))
            .child(label)
            .on_click(cx.listener(move |b, _, w, cx| b.go(page.clone(), w, cx)))
    }
    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut side = v()
            .w(px(201.))
            .flex_shrink_0()
            .bg(rgb(SIDE))
            .border_r_1()
            .border_color(rgb(LINE))
            .px_3()
            .gap_1()
            .child(titlebar("sidebar-titlebar", px(49.), false, div()))
            .child(
                h().px_2()
                    .gap_2()
                    .mb_5()
                    .child(icon(I::Compass, MINT, 25.))
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Pfadfinder"),
            )
            .child(caption("WORKSPACE").pl_3().mb_1())
            .child(self.nav("Projects", I::FolderGit, Page::Projects, cx))
            .child(self.nav("Dev storage", I::HardDrive, Page::Storage, cx))
            .child(caption("FAVORITES").pl_3().mt_5().mb_1());
        for (label, dir, i) in FAVORITES {
            let p = self.home.join(dir);
            if p.is_dir() {
                side = side.child(self.nav(label, i, Page::Folder(p), cx));
            }
        }
        if let Some(folder) = &self.settings.folder {
            let shown = FAVORITES
                .iter()
                .any(|(_, dir, _)| self.home.join(dir) == *folder);
            if !shown && folder.is_dir() {
                let label = crate::browser::name(folder);
                side = side.child(self.nav(label, I::Folder, Page::Folder(folder.clone()), cx));
            }
        }
        side.child(div().flex_1())
            .child(
                h().id("settings")
                    .gap_2()
                    .px_3()
                    .h(px(32.))
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(LINE)))
                    .text_color(rgb(DIM))
                    .child(icon(I::Settings, DIM, 15.))
                    .child("Settings")
                    .child(div().flex_1())
                    .child(format!("{},", crate::system::MOD))
                    .on_click(cx.listener(|b, _, w, cx| b.toggle_settings(w, cx))),
            )
            .child(
                h().px_3()
                    .mb_4()
                    .gap_2()
                    .child(icon(I::Command, DIM, 15.))
                    .text_color(rgb(DIM))
                    .child("Quick actions")
                    .child(div().flex_1())
                    .child(format!("{}K", crate::system::MOD))
                    .id("commands")
                    .cursor_pointer()
                    .on_click(cx.listener(|b, _, w, cx| b.toggle_palette(w, cx))),
            )
    }
    fn item(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let row = &self.rows[index];
        let project = self.page == Page::Projects;
        let (glyph, tint) = style(row, project);
        let active = index == self.selected;
        let label = if row.subtitle.is_empty() {
            "Git".into()
        } else {
            row.subtitle.clone()
        };
        let (branch, detail) = row.detail.split_once(" · ").unwrap_or(("", &row.detail));
        let status = if detail == "Clean" {
            MINT
        } else if detail.contains("change") {
            0xffc787
        } else {
            DIM
        };
        h().w_full()
            .id(("item", index))
            .h(px(51.))
            .gap_3()
            .px_3()
            .rounded(px(8.))
            .cursor_pointer()
            .bg(rgb(if active { 0x243b36 } else { BASE }))
            .when(!active, |d| d.hover(|x| x.bg(rgb(0x202328))))
            .child(
                h().justify_center()
                    .size(px(31.))
                    .rounded(px(8.))
                    .bg(rgba((tint << 8) | 23))
                    .child(icon(glyph, tint, 17.)),
            )
            .child(
                v().flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(row.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(DIM))
                            .truncate()
                            .child(if project {
                                label
                            } else {
                                row.path
                                    .strip_prefix(&self.home)
                                    .unwrap_or(&row.path)
                                    .display()
                                    .to_string()
                            }),
                    ),
            )
            .when(!branch.is_empty(), |d| {
                d.child(
                    h().w(px(126.))
                        .gap_1()
                        .text_color(rgb(DIM))
                        .text_size(px(12.))
                        .child(icon(I::GitBranch, DIM, 13.))
                        .child(div().truncate().child(branch.to_string())),
                )
            })
            .child(
                div()
                    .w(px(92.))
                    .text_right()
                    .text_size(px(12.))
                    .text_color(rgb(status))
                    .truncate()
                    .child(detail.to_string()),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |b, _, w, cx| {
                    cx.stop_propagation();
                    b.selected = index;
                    b.toggle_palette(w, cx);
                }),
            )
            .on_click(cx.listener(move |b, event: &ClickEvent, w, cx| {
                b.selected = index;
                if event.click_count() == 2 {
                    b.act("Open", w, cx)
                }
                cx.notify()
            }))
    }
    pub fn action_title(&self, title: &'static str) -> &'static str {
        match title {
            "Terminal" => self.settings.terminal,
            "Editor" => self.settings.editor,
            _ => title,
        }
    }
    fn inspector(&self) -> impl IntoElement {
        let mut pane = v()
            .id("inspector")
            .overflow_y_scroll()
            .w(px(248.))
            .flex_shrink_0()
            .p_5()
            .bg(rgb(0x191b1f))
            .border_l_1()
            .border_color(rgb(LINE));
        let Some(row) = self.rows.get(self.selected) else {
            return pane.child(caption("NO SELECTION"));
        };
        let (glyph, tint) = style(row, self.page == Page::Projects);
        pane = pane
            .child(
                h().mt_3()
                    .mb_4()
                    .size(px(58.))
                    .rounded(px(15.))
                    .justify_center()
                    .bg(rgba((tint << 8) | 25))
                    .child(icon(glyph, tint, 30.)),
            )
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(row.name.clone()),
            )
            .child(
                div()
                    .mt_2()
                    .truncate()
                    .text_color(rgb(DIM))
                    .text_size(px(12.))
                    .child(
                        row.path
                            .to_string_lossy()
                            .replace(&*self.home.to_string_lossy(), "~/")
                            .replace("//", "/"),
                    ),
            )
            .child(caption("DETAILS").mt_6().mb_2());
        for (k, value) in [
            ("Type", row.subtitle.clone()),
            (
                if self.page == Page::Projects {
                    "Git"
                } else {
                    "Size"
                },
                row.detail.clone(),
            ),
        ] {
            if !value.is_empty() {
                pane = pane.child(
                    h().h(px(27.))
                        .gap_3()
                        .child(div().text_color(rgb(DIM)).child(k))
                        .child(div().flex_1().text_right().truncate().child(value)),
                )
            }
        }
        pane
    }
    pub(super) fn actions(&self) -> Vec<(&'static str, I)> {
        let mut list = vec![
            ("Open", I::ArrowUpRight),
            ("Reveal", I::FolderOpen),
            ("Editor", I::CodeXml),
            ("Terminal", I::SquareTerminal),
            ("Copy path", I::Copy),
        ];
        if self.rows.get(self.selected).is_some_and(|r| r.image) {
            list.extend([("Save PNG", I::FileImage), ("Save JPEG", I::FileImage)])
        }
        list.push(("Move to Trash", I::Trash));
        list
    }
}
impl Render for Browser {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "desktop-bench")]
        crate::metrics::observe(self, _window, cx);
        #[cfg(feature = "desktop-takes")]
        crate::takes::observe(self, _window, cx);
        let title = match &self.page {
            Page::Projects => "Projects".into(),
            Page::Storage => "Developer storage".into(),
            Page::Folder(p) => name(p),
        };
        let count = self.rows.len();
        let mut navigation = h().gap_1();
        for (id, direction, glyph) in [
            ("back", NavigationDirection::Back, I::ChevronLeft),
            ("forward", NavigationDirection::Forward, I::ChevronRight),
        ] {
            let enabled = self.history.available(direction);
            navigation = navigation.child(
                h().id(id)
                    .size(px(28.))
                    .justify_center()
                    .rounded_md()
                    .child(icon(glyph, if enabled { TEXT } else { 0x535962 }, 18.))
                    .when(enabled, |d| {
                        d.cursor_pointer()
                            .hover(|d| d.bg(rgb(LINE)))
                            // Pressing a button must not drag or maximize the window.
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |b, _, w, cx| b.navigate(direction, w, cx)))
                    }),
            );
        }
        let header = h()
            .size_full()
            .gap_3()
            .px_4()
            .child(navigation)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(title),
            )
            .child(
                caption(&count.to_string())
                    .rounded_md()
                    .px_2()
                    .py_1()
                    .bg(rgb(LINE)),
            )
            .child(div().flex_1())
            .child(
                h().w(px(305.))
                    .px_2()
                    .gap_2()
                    .bg(rgb(0x24272c))
                    .rounded(px(8.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(icon(I::Search, DIM, 15.))
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.input).appearance(false).cleanable(true)),
                    )
                    .child(caption(&format!("{}F", crate::system::MOD))),
            );
        let mut center = v().flex_1().min_w_0().px_3().pt_2().child(
            h().px_3()
                .h(px(31.))
                .gap_3()
                .child(caption("NAME").flex_1())
                .when(self.page == Page::Projects, |d| {
                    d.child(caption("BRANCH").w(px(126.)))
                })
                .child(
                    caption(if self.page == Page::Projects {
                        "STATUS"
                    } else {
                        "SIZE"
                    })
                    .w(px(92.))
                    .text_right(),
                ),
        );
        if self.page == Page::Storage {
            center = center.child(div().p_3().text_size(px(22.)).child(format!(
                "{} in build folders",
                bytes(self.rows.iter().map(|r| r.bytes).sum())
            )))
        }
        if count == 0 {
            center = center.child(div().p_5().text_color(rgb(DIM)).child(
                if self.notice.ends_with('…') {
                    self.notice.clone()
                } else {
                    "No results".into()
                },
            ))
        } else {
            center = center.child(
                uniform_list(
                    "rows",
                    count,
                    cx.processor(|b, range: std::ops::Range<usize>, _, cx| {
                        range.map(|i| b.item(i, cx)).collect()
                    }),
                )
                .track_scroll(&self.scroll)
                .w_full()
                .flex_1(),
            )
        }
        let footer = h()
            .px_4()
            .h(px(32.))
            .gap_2()
            .text_size(px(11.))
            .text_color(rgb(DIM))
            .border_t_1()
            .border_color(rgb(LINE))
            .child(div().size(px(6.)).rounded_full().bg(rgb(MINT)))
            .child(div().flex_1().truncate().child(self.notice.clone()))
            .child(format!(
                "↑ ↓  Select      ↵  Open      {}R  Refresh",
                crate::system::MOD
            ));
        h().items_stretch()
            .size_full()
            .text_size(px(13.))
            .text_color(rgb(TEXT))
            .bg(rgb(BASE))
            .capture_key_down(cx.listener(Self::key))
            .capture_any_mouse_down(cx.listener(|b, event: &MouseDownEvent, w, cx| {
                if let MouseButton::Navigate(direction) = event.button {
                    cx.stop_propagation();
                    if !b.commands && !b.settings.visible {
                        b.navigate(direction, w, cx)
                    }
                }
            }))
            .child(self.sidebar(cx))
            .child(
                v().flex_1()
                    .min_w_0()
                    .child(
                        titlebar("header-titlebar", px(54.), true, header)
                            .border_b_1()
                            .border_color(rgb(LINE)),
                    )
                    .child(
                        h().items_stretch()
                            .flex_1()
                            .min_h_0()
                            .child(center)
                            .child(self.inspector()),
                    )
                    .child(footer),
            )
            .relative()
            .when(self.commands, |d| d.child(self.palette_view(cx)))
            .when(self.settings.visible, |d| d.child(self.settings_view(cx)))
    }
}
