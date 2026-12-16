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

// pub fn load_dotfiles() -> Vec<Entry> {
//     let base = BaseDirectories::new()?;
//     let path = base.get_config_home();
//
//     let mut dotfiles: Vec<String> = vec![];
//     for entry in std::fs::read_dir(&path)? {
//         let entry = entry?;
//         let path = entry.path();
//         if path.is_dir() {
//             dotfiles.push(path.display().to_string());
//         }
//     }
// }

pub fn load_dotfiles() -> Result<Vec<Entry>, Box<dyn std::error::Error>> {
    let base = BaseDirectories::new()?;
    let path = base.get_config_home();

    let mut dotfiles = Vec::new();
    for entry in std::fs::read_dir(&path)? {
        let entry = entry?;
        let p = entry.path();
        if p.is_dir() {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            dotfiles.push(Entry {
                name,
                exec: p.display().to_string(),
                icon: String::new(),
                comment: String::new(),
            });
        }
    }
    Ok(dotfiles)
}

fn fuzzy_score(term: &str, target: &str) -> f64 {
    if term.is_empty() {
        return 0.0;
    }
    if target.is_empty() {
        return -1e9;
    }

    let term: Vec<char> = term.chars().collect();
    let target: Vec<char> = target.chars().collect();

    let mut score = 0.0;
    let mut term_index = 0;
    let mut last_match: i32 = -2;
    let mut consecutive = 0;

    for (target_index, &tc) in target.iter().enumerate() {
        if term_index >= term.len() {
            break;
        }
        if tc != term[term_index] {
            continue;
        }

        let mut char_score = 0.0;
        if target_index == 0 {
            char_score += 2.0;
        } else {
            let prev = target[target_index - 1];
            if matches!(prev, ' ' | '-' | '_' | '.' | '/') {
                char_score += 1.0;
            }
        }

        if last_match == target_index as i32 - 1 {
            consecutive += 1;
            char_score += 1.0 + consecutive as f64 * 0.5;
        } else {
            consecutive = 0;
            if last_match >= 0 {
                let gap = target_index as i32 - last_match - 1;
                char_score -= gap as f64 * 0.5;
            }
        }

        score += char_score;
        last_match = target_index as i32;
        term_index += 1;
    }

    if term_index < term.len() {
        return -1e9;
    }

    score -= target.len() as f64 * 0.01;
    score
}

pub fn fuzzy_score_multi(query: &str, target: &str) -> f64 {
    let terms: Vec<&str> = query.split_whitespace().collect();
    if terms.is_empty() {
        return 0.0;
    }

    let mut total = 0.0;
    for term in terms {
        let s = fuzzy_score(term, target);
        if s < -1e8 {
            return -1e9;
        }
        total += s;
    }
    total
}
