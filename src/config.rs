use serde::Deserialize;
use std::fs::File;
use std::io::BufReader;
use xdg::BaseDirectories;

#[derive(Debug, Deserialize)]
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

        // let mut dotfiles: Vec<String> = vec![];
        // for entry in std::fs::read_dir(&config_home)? {
        //     let entry = entry?;
        //     let path = entry.path();
        //     if path.is_dir() {
        //         dotfiles.push(path.display().to_string());
        //     }
        // }
        let contents = std::fs::read_to_string(&path).unwrap_or_else(|_| String::new());

        let cfg: Config = serde_json::from_str(&contents).unwrap_or_default();

        Ok(cfg)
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

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Style {
    pub screen_width: i32,
    pub screen_height: i32,
    pub vertical_position: String,

    pub status_bar_visible: bool,
    pub status_bar_position: String,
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
            status_bar_position: "bottom".to_string(),
            status_bar_height: 20,
            status_bar_gap: 12,
            status_bar_pill_padding: 14,
            status_bar_style: "tmux".to_string(),

            layout_margin: 16,
            layout_spacing: 12,
            search_padding: 8,

            item_height: 44,
            item_padding: 12,
            icon_size: 24,
            icon_spacing: 10,

            radius_window: 14,
            radius_item: 8,
            border_width: 2,

            font_family: "monospace".to_string(),
            font_size_search: 18,
            font_size_title: 14,
            font_size_comment: 11,
            font_bold: false,
            columns: 1,
        }
    }
}

#[derive(Debug)]
pub struct Theme {
    pub bg: [u8; 4],
    pub bg_input: [u8; 4],
    pub fg: [u8; 4],
    pub fg_dim: [u8; 4],
    pub border: [u8; 4],
    pub selection: [u8; 4],
    pub accent: [u8; 4],
    pub status_bar_bg: [u8; 4],
    pub status_bar_fg: [u8; 4],
    pub status_bar_pill: [u8; 4],
}

impl Theme {
    pub fn load(name: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let base = BaseDirectories::new()?;
        let path = base
            .get_config_home()
            .join("ahoiprank")
            .join("themes")
            .join(format!("{name}.json"));

        if path.exists() {
            let contents = std::fs::read_to_string(&path)?;
            Ok(serde_json::from_str(&contents)?)
        } else {
            Ok(Theme::default())
        }
    }
    pub fn list_available() -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let base = BaseDirectories::new()?;
        let dir = base.get_config_home().join("ahoiprank").join("themes");
        let mut names = Vec::new();
        if dir.is_dir() {
            for entry in std::fs::read_dir(&dir)? {
                let path = entry?.path();
                if path.extension().and_then(|e| e.to_str()) == Some("json") {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        names.push(stem.to_string());
                    }
                }
            }
        }
        names.sort();
        Ok(names)
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            bg: parse_hex("#2e3440"),
            bg_input: parse_hex("#3b4252"),
            fg: parse_hex("#d8dee9"),
            fg_dim: parse_hex("#616e88"),
            border: parse_hex("#4c566aff"),
            selection: parse_hex("#434c5ef7"),
            accent: parse_hex("#88c0d0"),
            status_bar_bg: parse_hex("#292e39"),
            status_bar_fg: parse_hex("#d8dee9"),
            status_bar_pill: parse_hex("#a3be8c"),
        }
    }
}

fn parse_hex(s: &str) -> [u8; 4] {
    let h = s.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(0);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(0);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(0);
    let a = if h.len() >= 8 {
        u8::from_str_radix(&h[6..8], 16).unwrap_or(0xFF)
    } else {
        0xFF
    };
    [b, g, r, a]
}

#[derive(Deserialize)]
struct RawTheme {
    bg: String,
    bg_input: String,
    fg: String,
    fg_dim: String,
    border: String,
    selection: String,
    accent: String,
    status_bar_bg: String,
    status_bar_fg: String,
    status_bar_pill: String,
}

impl<'de> Deserialize<'de> for Theme {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = RawTheme::deserialize(d)?;
        Ok(Theme {
            bg: parse_hex(&raw.bg),
            bg_input: parse_hex(&raw.bg_input),
            fg: parse_hex(&raw.fg),
            fg_dim: parse_hex(&raw.fg_dim),
            border: parse_hex(&raw.border),
            selection: parse_hex(&raw.selection),
            accent: parse_hex(&raw.accent),
            status_bar_bg: parse_hex(&raw.status_bar_bg),
            status_bar_fg: parse_hex(&raw.status_bar_fg),
            status_bar_pill: parse_hex(&raw.status_bar_pill),
        })
    }
}
