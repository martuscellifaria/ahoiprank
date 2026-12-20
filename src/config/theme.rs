use serde::Deserialize;
use xdg::BaseDirectories;

#[derive(Debug)]
pub struct Theme {
    pub bg: [u8; 4],
    pub bg_input: [u8; 4],
    pub fg: [u8; 4],
    pub fg_dim: [u8; 4],
    pub border: [u8; 4],
    pub selection: [u8; 4],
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
            selection: parse_hex("#434c5e"),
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
            status_bar_bg: parse_hex(&raw.status_bar_bg),
            status_bar_fg: parse_hex(&raw.status_bar_fg),
            status_bar_pill: parse_hex(&raw.status_bar_pill),
        })
    }
}
