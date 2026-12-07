mod app;
mod caches;
mod cleanup;
mod explorer;
mod history;
mod ipc;
mod overview;
mod rules;
mod theme;
mod treemap;

use std::borrow::Cow;
use std::path::PathBuf;

use dclean_core::{Config, config_dir, expand_home};
use gpui_kit::*;

// Lucide icons of the mockup that are not in the default component bundle.
gpui_kit::assets::icon_assets!(ExtraIcons, [Trash, Shield, Terminal]);

/// The default component icons plus `ExtraIcons`.
struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match ExtraIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut list = ExtraIcons.list(path)?;
        list.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(list)
    }
}

fn main() {
    let dir = config_dir();
    let config = match Config::load_from(&dir) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("dclean: {e}; using the default settings");
            Config::default()
        }
    };
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .or_else(|| config.scan.roots.first().map(|r| expand_home(r)))
        .filter(|p| p.is_dir())
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .expect("pass a folder to scan");

    gpui_kit::application()
        .with_assets(AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::install(cx);
            app::set_mono(
                gpui_kit::component::Theme::global(cx)
                    .mono_font_family
                    .clone(),
            );
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1280.), px(860.)),
                    cx,
                ))),
                ..WindowOptions::default()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| app::DcleanApp::new(root, dir, config, window, cx))
            })
            .expect("failed to open window");
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            cx.activate(true);
        });
}
