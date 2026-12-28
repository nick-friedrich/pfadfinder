mod browser;
mod catalog;
mod history;
#[cfg(feature = "desktop-bench")]
mod metrics;
mod palette;
mod settings;
mod system;
#[cfg(feature = "desktop-takes")]
mod takes;
mod trash;
mod view;
mod worker;

use gpui::{prelude::*, *};
use gpui_component::{Root, Theme, ThemeMode};
use gpui_kit_assets::AllAssets;

fn main() {
    // Without a display server GPUI starts headless and the app runs with no window.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("WAYLAND_SOCKET").is_none()
    {
        eprintln!("Pfadfinder needs a Wayland session: WAYLAND_DISPLAY is not set.");
        std::process::exit(1);
    }
    gpui_platform::application()
        .with_assets(AllAssets)
        .run(|cx| {
            gpui_component::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1170.), px(748.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(940.), px(540.))),
                    // Wayland desktops look up the name and icon in the .desktop file with this name.
                    app_id: Some("de.nick-friedrich.pfadfinder.native".into()),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Pfadfinder".into()),
                        appears_transparent: true,
                        traffic_light_position: Some(point(px(18.), px(20.))),
                    }),
                    ..Default::default()
                },
                |win, cx| {
                    let view = cx.new(|cx| browser::Browser::new(win, cx));
                    cx.new(|cx| Root::new(view, win, cx))
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
