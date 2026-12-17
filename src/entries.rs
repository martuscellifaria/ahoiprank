use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use serde::Serialize;
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};
use xdg::BaseDirectories;

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub exec: String,
    pub comment: String,
    pub icon: String,
}

#[derive(Serialize, Deserialize)]
struct ScriptsFile {
    scripts: Vec<ScriptItem>,
}

#[derive(Serialize, Deserialize)]
struct ScriptItem {
    name: String,
    script: String,
    #[serde(skip_serializing_if = "Option::is_none")]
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
                format!("{}; exec \"${{SHELL:-sh}}\"", item.script)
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

pub fn save_and_build_script(raw_query: &str, terminal: &str) -> Option<String> {
    let mut persistent = false;
    let mut kept_parts = Vec::new();
    for token in raw_query.split_whitespace() {
        if token == "--persistent" {
            persistent = true;
        } else {
            kept_parts.push(token);
        }
    }

    let script = kept_parts.join(" ");
    if script.is_empty() {
        return None;
    }

    if let Ok(base) = BaseDirectories::new() {
        let path = base.get_config_home().join("ahoiprank/scripts.json");
        let mut parsed = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<ScriptsFile>(&s).ok())
            .unwrap_or(ScriptsFile {
                scripts: Vec::new(),
            });

        if !parsed.scripts.iter().any(|item| item.script == script) {
            parsed.scripts.push(ScriptItem {
                name: script.clone(),
                script: script.clone(),
                icon: Some("utilities-terminal".to_string()),
                persistent_terminal: persistent,
            });
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(&parsed) {
                let _ = fs::write(&path, json);
            }
        }
    }

    let cmd = if persistent {
        format!("{script}; exec \"${{SHELL:-sh}}\"")
    } else {
        script
    };
    Some(format!(
        "{} -e sh -c {}",
        terminal,
        shell_single_quote(&cmd)
    ))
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

#[derive(Serialize, Deserialize)]
struct ProjectsCacheFile {
    projects: Vec<CachedProject>,
}

#[derive(Serialize, Deserialize)]
struct CachedProject {
    name: String,
    path: String,
    #[serde(default = "default_folder_icon")]
    icon: String,
}

fn default_folder_icon() -> String {
    "folder".to_string()
}

fn should_prune_dir(name: &str) -> bool {
    matches!(
        name,
        ".cache"
            | ".local"
            | ".config"
            | ".var"
            | ".flatpak"
            | ".snap"
            | ".steam"
            | ".steamapps"
            | ".mozilla"
            | ".thunderbird"
            | ".oh-my-zsh"
            | ".vscode"
            | ".vscode-server"
            | ".vscode-oss"
            | ".emacs.d"
            | ".idea"
            | ".vs"
            | ".atom"
            | ".tmux"
            | ".byobu"
            | ".screen"
            | ".gnupg"
            | ".ssh"
            | ".cargo"
            | ".rustup"
            | ".gradle"
            | ".m2"
            | ".ivy2"
            | ".sbt"
            | ".npm"
            | ".nvm"
            | ".yarn"
            | ".pnpm-store"
            | ".bun"
            | ".deno"
            | ".gem"
            | ".bundle"
            | ".rbenv"
            | ".rvm"
            | ".pyenv"
            | ".pipx"
            | ".conda"
            | ".anaconda"
            | ".julia"
            | ".cabal"
            | ".stack"
            | ".ghcup"
            | ".opam"
            | ".mix"
            | ".hex"
            | ".composer"
            | ".nuget"
            | "node_modules"
            | "target"
            | "vendor"
            | "venv"
            | ".venv"
            | "site-packages"
            | "__pycache__"
            | ".pytest_cache"
            | ".mypy_cache"
            | ".ruff_cache"
            | ".tox"
            | ".nox"
            | ".eggs"
            | "dist"
            | "build"
            | "out"
            | ".next"
            | ".nuxt"
            | ".svelte-kit"
            | ".parcel-cache"
            | ".turbo"
            | ".cache-loader"
            | "bower_components"
    )
}

fn scan_git_repos(root: &Path, found: &mut Vec<PathBuf>) {
    if root.join(".git").exists() {
        found.push(root.to_path_buf());
        return;
    }
    let Ok(rd) = fs::read_dir(root) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_dir() {
            continue;
        }
        if p.join(".git").exists() {
            found.push(p);
            continue;
        }
        let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if should_prune_dir(fname) {
            continue;
        }
        scan_git_repos(&p, found);
    }
}

fn project_entry(name: String, path: String, icon: String, terminal: &str, editor: &str) -> Entry {
    let cmd = format!("cd {} && exec {} .", shell_single_quote(&path), editor);
    let exec = format!("{} -e sh -c {}", terminal, shell_single_quote(&cmd));
    Entry {
        name,
        exec,
        comment: path,
        icon,
    }
}
pub fn load_projects(
    terminal: &str,
    editor: &str,
    refresh: bool,
) -> Result<Vec<Entry>, Box<dyn std::error::Error>> {
    let base = BaseDirectories::new()?;
    let cache_path = base.get_cache_home().join("ahoiprank/projects.json");

    if !refresh {
        if let Ok(raw) = fs::read_to_string(&cache_path) {
            if let Ok(cached) = serde_json::from_str::<ProjectsCacheFile>(&raw) {
                let mut entries: Vec<Entry> = cached
                    .projects
                    .into_iter()
                    .filter(|p| !p.path.is_empty())
                    .map(|p| project_entry(p.name, p.path, p.icon, terminal, editor))
                    .collect();
                if !entries.is_empty() {
                    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                    return Ok(entries);
                }
            }
        }
    }

    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        eprintln!("projects: HOME is not set");
        return Ok(Vec::new());
    };
    let mut top = Vec::new();
    for entry in fs::read_dir(&home)?.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if fname.starts_with('.') || (!p.join(".git").exists() && should_prune_dir(fname)) {
            continue;
        }
        top.push(p);
    }

    let nthreads = std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 8))
        .unwrap_or(4);
    let next = AtomicUsize::new(0);
    let found = Mutex::new(Vec::<PathBuf>::new());

    std::thread::scope(|s| {
        for _ in 0..nthreads {
            s.spawn(|| {
                let mut local = Vec::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(dir) = top.get(i) else {
                        break;
                    };
                    scan_git_repos(dir, &mut local);
                }
                if !local.is_empty() {
                    found.lock().unwrap().extend(local);
                }
            });
        }
    });

    let mut repos = found.into_inner().unwrap();
    repos.sort();

    let cached_items: Vec<CachedProject> = repos
        .into_iter()
        .map(|p| {
            let path = p.to_string_lossy().into_owned();
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            CachedProject {
                name,
                path,
                icon: default_folder_icon(),
            }
        })
        .collect();

    if let Some(parent) = cache_path.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            eprintln!("projects: create_dir_all({parent:?}) failed: {e}");
        }
    }
    match serde_json::to_string_pretty(&ProjectsCacheFile {
        projects: cached_items
            .iter()
            .map(|c| CachedProject {
                name: c.name.clone(),
                path: c.path.clone(),
                icon: c.icon.clone(),
            })
            .collect(),
    }) {
        Ok(json) => {
            if let Err(e) = fs::write(&cache_path, json) {
                eprintln!("projects: write({cache_path:?}) failed: {e}");
            }
        }
        Err(e) => eprintln!("projects: serialize failed: {e}"),
    }

    let mut entries: Vec<Entry> = cached_items
        .into_iter()
        .map(|p| project_entry(p.name, p.path, p.icon, terminal, editor))
        .collect();
    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(entries)
}
