use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use xdg::BaseDirectories;

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub exec: String,
    pub comment: String,
    pub icon: String,
}

#[derive(Deserialize)]
struct ScriptsFile {
    scripts: Vec<ScriptItem>,
}

#[derive(Deserialize)]
struct ScriptItem {
    name: String,
    script: String,
    icon: Option<String>,
    #[serde(default)]
    persistent_terminal: bool,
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

pub fn load_dotfiles(
    terminal: &str,
    editor: &str,
) -> Result<Vec<Entry>, Box<dyn std::error::Error>> {
    let base = BaseDirectories::new()?;
    let path = base.get_config_home();

    let mut dotfiles = Vec::new();
    for entry in std::fs::read_dir(&path)? {
        let entry = entry?;
        let p = entry.path();
        if p.is_dir() {
            let full_path = p.to_string_lossy().into_owned();
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            dotfiles.push(Entry {
                name,
                exec: format!("{} -e {} {}", terminal, editor, p.display()),
                icon: "folder".to_string(),
                comment: full_path,
            });
        }
    }
    dotfiles.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(dotfiles)
}

fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn load_scripts(terminal: &str) -> Result<Vec<Entry>, Box<dyn std::error::Error>> {
    let base = BaseDirectories::new()?;
    let path = base.get_config_home().join("ahoiprank/scripts.json");
    let raw = fs::read_to_string(&path)?;
    let parsed: ScriptsFile = serde_json::from_str(&raw)?;

    let mut scripts: Vec<Entry> = parsed
        .scripts
        .into_iter()
        .map(|item| {
            let cmd = if item.persistent_terminal {
                format!("{}; exec \"${{SHELL:-/bin/sh}}\"", item.script)
            } else {
                item.script.clone()
            };
            let exec = format!("{} -e sh -c {}", terminal, shell_single_quote(&cmd));
            Entry {
                name: item.name,
                exec,
                comment: item.script,
                icon: item
                    .icon
                    .unwrap_or_else(|| "utilities-terminal".to_string()),
            }
        })
        .collect();

    scripts.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(scripts)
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
