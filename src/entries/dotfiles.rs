use super::Entry;
use xdg::BaseDirectories;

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
