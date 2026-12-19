//! RustyFytmg — a fast native task manager for Windows with six UI styles.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod config;
mod format;
mod model;
mod platform;
mod sampler;
mod ui;

use model::{Page, UiVariant, UpdateSpeed};
use std::sync::Arc;

const HELP: &str = "\
RustyFytmg — Task Manager for Windows

USAGE:
    rustyfytmg.exe [OPTIONS]

OPTIONS:
    --ui <STYLE>       Start with a UI style:
                       classic, fluent, dashboard, compact, sidebar, focus
    --page <PAGE>      Start on a page:
                       processes, performance, app-history, startup, users,
                       details, services, settings
    --speed <SPEED>    Update speed: high, normal, low, paused
    -V, --version      Print the version and exit
    -h, --help         Print this help and exit

KEYBOARD:
    F5                 Refresh now
    Ctrl+N             Run new task
    Ctrl+1 … Ctrl+8    Switch page
    Esc                Close the current dialog

Settings are saved to %APPDATA%\\RustyFytmg\\settings.conf on Windows.
";

struct Cli {
    settings: config::Settings,
    page_override: Option<Page>,
    show_help: bool,
    show_version: bool,
}

fn parse_cli() -> Result<Cli, String> {
    let mut settings = config::load_settings();
    let mut page_override: Option<Page> = None;
    let mut show_help = false;
    let mut show_version = false;
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        let (key, inline_value) = match arg.split_once('=') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (arg.clone(), None),
        };
        let mut value = |name: &str| -> Result<String, String> {
            if let Some(v) = inline_value.clone() {
                return Ok(v);
            }
            args.next().ok_or_else(|| format!("Missing value for {name}. Run with --help for usage."))
        };
        match key.as_str() {
            "-h" | "--help" => show_help = true,
            "-V" | "--version" => show_version = true,
            "--ui" => {
                let v = value("--ui")?;
                let ui = UiVariant::from_id(&v)
                    .ok_or_else(|| format!("Unknown UI style '{v}'. Use classic, fluent, dashboard, compact, sidebar or focus."))?;
                settings.ui = ui;
            }
            "--page" => {
                let v = value("--page")?;
                let page = Page::from_id(&v).ok_or_else(|| {
                    format!("Unknown page '{v}'. Use processes, performance, app-history, startup, users, details, services or settings.")
                })?;
                page_override = Some(page);
            }
            "--speed" => {
                let v = value("--speed")?;
                let speed = UpdateSpeed::from_id(&v)
                    .ok_or_else(|| format!("Unknown speed '{v}'. Use high, normal, low or paused."))?;
                settings.update_speed = speed;
            }
            other => {
                return Err(format!("Unknown option '{other}'. Run with --help for usage."));
            }
        }
    }
    Ok(Cli {
        settings,
        page_override,
        show_help,
        show_version,
    })
}

fn main() {
    let cli = match parse_cli() {
        Ok(cli) => cli,
        Err(err) => {
            eprintln!("rustyfytmg: {err}");
            std::process::exit(2);
        }
    };
    if cli.show_help {
        print!("{HELP}");
        return;
    }
    if cli.show_version {
        println!("rustyfytmg {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let icon = egui::viewport::IconData {
        rgba: include_bytes!("../assets/icon_64.rgba").to_vec(),
        width: 64,
        height: 64,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustyFytmg — Task Manager")
            .with_app_id("rustyfytmg")
            .with_inner_size([1320.0, 840.0])
            .with_min_inner_size([1060.0, 660.0])
            .with_icon(Arc::new(icon)),
        ..Default::default()
    };

    let settings = cli.settings;
    let page_override = cli.page_override;
    let result = eframe::run_native(
        "RustyFytmg",
        options,
        Box::new(move |cc| Ok(Box::new(app::RustyApp::new(cc, settings, page_override)))),
    );
    if let Err(err) = result {
        eprintln!("rustyfytmg: failed to start the window: {err}");
        std::process::exit(1);
    }
}
