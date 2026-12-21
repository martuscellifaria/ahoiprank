mod theme;

pub use theme::Theme;

use serde::{Deserialize, Serialize};
use xdg::BaseDirectories;

#[derive(Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub text_editor: String,
    pub terminal: String,
    pub style: Style,
    pub theme: String,
}

impl Config {
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let base = BaseDirectories::new()?;
        let path = base.get_config_home().join("ahoiprank").join("config.json");
        let contents = std::fs::read_to_string(&path).unwrap_or_else(|_| String::new());
        let cfg: Config = serde_json::from_str(&contents).unwrap_or_default();
        Ok(cfg)
    }

    pub fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        let base = BaseDirectories::new()?;
        let dir = base.get_config_home().join("ahoiprank");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("config.json");
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    pub fn load_theme(&self) -> Result<Theme, Box<dyn std::error::Error>> {
        Theme::load(&self.theme)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            text_editor: "vim".to_string(),
            terminal: "alacritty".to_string(),
            style: Style::default(),
            theme: "default".to_string(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Style {
    pub screen_width: i32,
    pub screen_height: i32,
    pub vertical_position: String,

    pub status_bar_visible: bool,
    pub status_bar_height: i32,
    pub status_bar_gap: i32,
    pub status_bar_pill_padding: i32,
    pub status_bar_style: String,

    pub layout_margin: i32,
    pub layout_spacing: i32,
    pub search_padding: i32,

    pub item_height: i32,
    pub item_padding: i32,
    pub icon_size: i32,
    pub icon_spacing: i32,

    pub radius_window: i32,
    pub radius_item: i32,
    pub border_width: i32,

    pub font_family: String,
    pub font_size_search: i32,
    pub font_size_title: i32,
    pub font_size_comment: i32,
    pub font_bold: bool,
    pub columns: i32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            screen_width: 640,
            screen_height: 420,
            vertical_position: "center".to_string(),

            status_bar_visible: true,
            status_bar_height: 20,
            status_bar_gap: 12,
            status_bar_pill_padding: 14,
            status_bar_style: "tmux".to_string(),

            layout_margin: 16,
            layout_spacing: 12,
            search_padding: 16,

            item_height: 44,
            item_padding: 12,
            icon_size: 24,
            icon_spacing: 10,

            radius_window: 0,
            radius_item: 0,
            border_width: 0,

            font_family: "monospace".to_string(),
            font_size_search: 18,
            font_size_title: 14,
            font_size_comment: 11,
            font_bold: false,
            columns: 1,
        }
    }
}
