use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

fn default_true() -> bool {
    true
}

fn default_step() -> i32 {
    20
}

fn default_font() -> String {
    "Segoe UI".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub x: i32,
    pub y: i32,
    pub font_size: f32,
    pub show_seconds: bool,
    pub locked: bool,
    #[serde(default = "default_true")]
    pub auto_center_x: bool,
    #[serde(default = "default_step")]
    pub step_px: i32,
    #[serde(default = "default_font")]
    pub font_name: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            x: -1,
            y: 120,
            font_size: 128.0,
            show_seconds: false,
            locked: false,
            auto_center_x: true,
            step_px: 20,
            font_name: default_font(),
        }
    }
}

impl Config {
    pub fn config_path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("config.json")))
            .unwrap_or_else(|| PathBuf::from("config.json"))
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<Config>(&text) {
                return cfg;
            }
        }
        let cfg = Self::default();
        cfg.save();
        cfg
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, text);
        }
    }
}
