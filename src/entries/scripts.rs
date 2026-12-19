use super::{Entry, shell_single_quote};
use serde::{Deserialize, Serialize};
use std::fs;
use xdg::BaseDirectories;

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
