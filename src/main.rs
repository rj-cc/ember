#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use std::path::PathBuf;

use ember::ui::EmberApp;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut initial_file: Option<PathBuf> = None;
    let mut initial_music_dir: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        if args[i] == "--music-dir" {
            if let Some(dir) = args.get(i + 1) {
                initial_music_dir = Some(PathBuf::from(dir));
                i += 2;
                continue;
            }
        } else if initial_file.is_none() {
            let p = PathBuf::from(&args[i]);
            if p.is_dir() {
                initial_music_dir = Some(p);
            } else {
                initial_file = Some(p);
            }
        }
        i += 1;
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Ember")
        .with_inner_size([1000.0, 640.0])
        .with_min_inner_size([760.0, 480.0]);
    if let Some(icon) = ember::ui::theme::window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Ember",
        options,
        Box::new(move |cc| Ok(Box::new(EmberApp::new(cc, initial_file, initial_music_dir)))),
    )
}
