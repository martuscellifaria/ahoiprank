use super::{Entry, shell_single_quote};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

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
) -> Result<Vec<Entry>, Box<dyn std::error::Error>> {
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

    let mut entries: Vec<Entry> = found
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|p| {
            let path = p.to_string_lossy().into_owned();
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            project_entry(name, path, default_folder_icon(), terminal, editor)
        })
        .collect();
    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(entries)
}
