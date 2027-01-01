use eframe::egui;
use hexaplay::{gpu, motion, rng::Rng, ui::{App, Device}};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

pub fn main() -> eframe::Result {
    // `hexaplay --server [port]` is only the relay, without a window, for computers that always run.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--server") {
        let port = args.get(2).and_then(|p| p.parse().ok()).unwrap_or(hexaplay::net::PORT);
        match hexaplay::relay::Relay::start(port) {
            Ok(r) => {
                println!("The HexaPlay server runs on port {}", r.port);
                loop {
                    std::thread::park();
                }
            }
            Err(e) => {
                eprintln!("The server could not start on port {port}: {e}");
                std::process::exit(1);
            }
        }
    }
    motion::detect();
    let view = egui::ViewportBuilder::default()
        .with_inner_size([960.0, 760.0])
        .with_min_inner_size([360.0, 420.0])
        .with_title("HexaPlay")
        .with_app_id("hexaplay")
        .with_icon(hexa_ui::window_icon(&hexa_ui::PLAY))
        .with_fullscreen(false);
    let tries = gpu::attempts();
    // Another graphics system is tried only if the window never came up.
    let started = Rc::new(Cell::new(false));
    let mut result = Ok(());
    for (i, backends) in tries.iter().enumerate() {
        #[allow(unused_mut)]
        let mut options = eframe::NativeOptions { viewport: view.clone(), centered: true, wgpu_options: gpu::config(*backends, i + 1 == tries.len()), ..Default::default() };
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            options.event_loop_builder = Some(Box::new(|b| {
                b.with_default_menu(false);
            }));
        }
        let up = started.clone();
        result = eframe::run_native(
            "HexaPlay",
            options,
            Box::new(move |cc| {
                up.set(true);
                let file = data_dir().map(|d| d.join("settings.json"));
                let saved = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok());
                let write = file.map(|f| Box::new(move |t: &str| write(&f, t)) as Box<dyn Fn(&str)>);
                Ok(Box::new(App::new(&cc.egui_ctx, saved.as_deref(), write, Rng::from_time(), Device { search: true, serve: true, sound: true, ..Default::default() }).on(cc)))
            }),
        );
        if result.is_ok() || started.get() {
            break;
        }
    }
    if let Err(e) = &result {
        // Release builds have no console, so say it in a window.
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("HexaPlay")
            .set_description(format!("HexaPlay cannot draw its window. Updating the graphics driver may help.\n\n{e}"))
            .show();
    }
    result
}

/// Writes a new file first, so that a crash in between loses nothing.
fn write(file: &std::path::Path, text: &str) {
    let new = file.with_extension("new");
    let _ = file.parent().map(std::fs::create_dir_all);
    if std::fs::write(&new, text).is_ok() {
        let _ = std::fs::rename(new, file);
    }
}

/// Folder for the settings.
fn data_dir() -> Option<PathBuf> {
    let var = |n| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    Some(base?.join("HexaPlay"))
}
