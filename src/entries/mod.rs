mod desktop;
mod dotfiles;
mod fuzzy;
mod projects;
mod scripts;

pub use desktop::load_entries;
pub use dotfiles::load_dotfiles;
pub use fuzzy::fuzzy_score_multi;
pub use projects::load_projects;
pub use scripts::{load_scripts, save_and_build_script};

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub exec: String,
    pub comment: String,
    pub icon: String,
}

pub(crate) fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
