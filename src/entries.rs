use std::{
    fs,
    path::{Path, PathBuf},
};


#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub exec: String,
}

fn desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(xdg) = std::env::var("XDG_DATA_DIRS") {
        for d in xdg.split(':') {
            dirs.push(PathBuf::from(d).join("applications"));
        }
    }
    else {
        dirs.push(PathBuf::from("/usr/local/share/applications"));
        dirs.push(PathBuf::from("/usr/share/applications"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/applications"));
    }
    return dirs;
}

fn parse_desktop(path: &Path) -> Option<Entry> {
    let data = fs::read_to_string(path).ok()?;
    let mut name = None;
    let mut exec = None;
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
        }
        else if let Some(v) = line.strip_prefix("Exec=") {
            let cleaned: String = v
                .split_whitespace()
                .filter(|s| !s.starts_with('%'))
                .collect::<Vec<_>>()
                .join(" ");
            exec = Some(cleaned);
        }
        else if line.starts_with("NoDisplay=true") || line.starts_with("Hidden=true") {
            hidden = true;
        }
    }
    if hidden {
        return None;
    }
    Some(Entry {
        name: name?,
        exec: exec?,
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
