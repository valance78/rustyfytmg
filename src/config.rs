//! Persistent user settings (a tiny key=value file, no extra dependencies).

use crate::model::{Page, UiVariant, UpdateSpeed};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub ui: UiVariant,
    pub default_page: Page,
    pub update_speed: UpdateSpeed,
    pub always_on_top: bool,
    pub minimize_on_use: bool,
    pub show_full_account: bool,
    pub show_more_details: bool,
    pub confirm_end_task: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ui: UiVariant::Fluent,
            default_page: Page::Processes,
            update_speed: UpdateSpeed::Normal,
            always_on_top: false,
            minimize_on_use: false,
            show_full_account: false,
            show_more_details: true,
            confirm_end_task: true,
        }
    }
}

impl Settings {
    pub fn from_text(text: &str) -> Self {
        let mut s = Self::default();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            match key {
                "ui" => {
                    if let Some(v) = UiVariant::from_id(value) {
                        s.ui = v;
                    }
                }
                "default_page" => {
                    if let Some(v) = Page::from_id(value) {
                        s.default_page = v;
                    }
                }
                "update_speed" => {
                    if let Some(v) = UpdateSpeed::from_id(value) {
                        s.update_speed = v;
                    }
                }
                "always_on_top" => s.always_on_top = parse_bool(value),
                "minimize_on_use" => s.minimize_on_use = parse_bool(value),
                "show_full_account" => s.show_full_account = parse_bool(value),
                "show_more_details" => s.show_more_details = parse_bool(value),
                "confirm_end_task" => s.confirm_end_task = parse_bool(value),
                _ => {}
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        format!(
            "# RustyFytmg settings\nui={}\ndefault_page={}\nupdate_speed={}\nalways_on_top={}\nminimize_on_use={}\nshow_full_account={}\nshow_more_details={}\nconfirm_end_task={}\n",
            self.ui.id(),
            self.default_page.id(),
            self.update_speed.id(),
            self.always_on_top,
            self.minimize_on_use,
            self.show_full_account,
            self.show_more_details,
            self.confirm_end_task
        )
    }
}

fn parse_bool(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

pub fn config_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("RustyFytmg").join("settings.conf");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home)
                .join(".config")
                .join("rustyfytmg")
                .join("settings.conf");
        }
    }
    PathBuf::from("rustyfytmg-settings.conf")
}

pub fn load_settings() -> Settings {
    let path = config_path();
    match fs::read_to_string(&path) {
        Ok(text) => Settings::from_text(&text),
        Err(_) => Settings::default(),
    }
}

pub fn save_settings_to(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create config folder: {e}"))?;
    }
    fs::write(path, settings.to_text()).map_err(|e| format!("cannot write config: {e}"))
}

pub fn save_settings(settings: &Settings) -> Result<(), String> {
    save_settings_to(&config_path(), settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_settings() {
        let mut s = Settings::default();
        s.ui = UiVariant::Dashboard;
        s.default_page = Page::Services;
        s.update_speed = UpdateSpeed::Paused;
        s.always_on_top = true;
        s.show_full_account = true;
        s.confirm_end_task = false;
        let text = s.to_text();
        let parsed = Settings::from_text(&text);
        assert_eq!(s, parsed);
    }

    #[test]
    fn ignores_unknown_values() {
        let parsed = Settings::from_text("ui=does-not-exist\nupdate_speed=paused\njunk\n");
        assert_eq!(parsed.ui, UiVariant::Fluent);
        assert_eq!(parsed.update_speed, UpdateSpeed::Paused);
    }
}
