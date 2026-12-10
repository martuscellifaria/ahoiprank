use std::{
    fs,
    path::{Path, PathBuf},
};

use xdg::BaseDirectories;

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub exec: String,
    pub comment: String,
    pub icon: String,
}

fn desktop_dirs() -> Vec<PathBuf> {
    let Ok(base) = BaseDirectories::new() else {
        return Vec::new();
    };

    std::iter::once(base.get_data_home())
        .chain(base.get_data_dirs())
        .map(|d| d.join("applications"))
        .filter(|p| p.is_dir())
        .collect()
}

fn parse_desktop(path: &Path) -> Option<Entry> {
    let data = fs::read_to_string(path).ok()?;
    let mut name = None;
    let mut exec = None;
    let mut comment = None;
    let mut icon = None;
    let mut hidden = false;
    let mut in_main = false;
    for line in data.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        if let Some(v) = line.strip_prefix("Name=") {
            if name.is_none() {
                name = Some(v.to_string());
            }
        } else if let Some(v) = line.strip_prefix("Comment=") {
            if comment.is_none() {
                comment = Some(v.to_string());
            }
        } else if let Some(v) = line.strip_prefix("Icon=") {
            if icon.is_none() {
                icon = Some(v.to_string());
            }
        } else if let Some(v) = line.strip_prefix("Exec=") {
            let cleaned: String = v
                .split_whitespace()
                .filter(|s| !s.starts_with('%'))
                .collect::<Vec<_>>()
                .join(" ");
            exec = Some(cleaned);
        } else if line.starts_with("NoDisplay=true") || line.starts_with("Hidden=true") {
            hidden = true;
        }
    }
    if hidden {
        return None;
    }
    Some(Entry {
        name: name?,
        exec: exec?,
        comment: comment?,
        icon: icon?,
    })
}

pub fn load_entries() -> Vec<Entry> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for dir in desktop_dirs() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) != Some("desktop") {
                continue;
            }
            let id = p.file_name().unwrap().to_string_lossy().to_string();
            if !seen.insert(id) {
                continue;
            }
            if let Some(en) = parse_desktop(&p) {
                out.push(en);
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}
