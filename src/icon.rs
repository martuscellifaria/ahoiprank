use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::OnceLock;
use xdg::BaseDirectories;

fn read_theme_name() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(base) = BaseDirectories::new() {
        let cfg = base.get_config_home();
        if let Ok(text) = std::fs::read_to_string(cfg.join("kdeglobals")) {
            let mut in_icons = false;
            for line in text.lines() {
                let line = line.trim();
                if line.starts_with('[') {
                    in_icons = line == "[Icons]";
                    continue;
                }
                if in_icons {
                    if let Some(val) = line.strip_prefix("Theme=") {
                        let t = val.trim();
                        if !t.is_empty() {
                            out.push(t.to_string());
                        }
                    }
                }
            }
        }
    }
    for fb in ["breeze-dark", "breeze", "Adwaita", "Humanity", "hicolor"] {
        if !out.iter().any(|x| x == fb) {
            out.push(fb.to_string());
        }
    }
    out
}

/// Returns ordered `(theme_root_dir, subdirs_from_index_theme)` without walking any files.
fn theme_search_dirs() -> &'static Vec<(PathBuf, Vec<String>)> {
    static DIRS: OnceLock<Vec<(PathBuf, Vec<String>)>> = OnceLock::new();
    DIRS.get_or_init(|| {
        let Ok(base) = BaseDirectories::new() else {
            return Vec::new();
        };
        let roots: Vec<PathBuf> = std::iter::once(base.get_data_home())
            .chain(base.get_data_dirs())
            .collect();

        let mut seen = HashSet::new();
        let mut queue = VecDeque::from(read_theme_name());
        let mut result = Vec::new();

        while let Some(theme) = queue.pop_front() {
            if !seen.insert(theme.clone()) {
                continue;
            }
            for root in &roots {
                let theme_dir = root.join("icons").join(&theme);
                let index_path = theme_dir.join("index.theme");
                let Ok(text) = std::fs::read_to_string(&index_path) else {
                    continue;
                };
                let mut subdirs = Vec::new();
                for line in text.lines() {
                    let line = line.trim();
                    if let Some(rest) = line.strip_prefix("Inherits=") {
                        for parent in rest.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                            if !seen.contains(parent) {
                                queue.push_back(parent.to_string());
                            }
                        }
                    } else if let Some(rest) = line
                        .strip_prefix("Directories=")
                        .or_else(|| line.strip_prefix("ScaledDirectories="))
                    {
                        for d in rest.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                            if !d.contains("symbolic") {
                                subdirs.push(d.to_string());
                            }
                        }
                    }
                }
                subdirs.sort_by_key(|d| {
                    if d.contains("48") || d.contains("64") {
                        0
                    } else if d.contains("scalable") || d.contains("32") {
                        1
                    } else {
                        2
                    }
                });
                result.push((theme_dir, subdirs));
            }
        }
        result
    })
}

pub fn resolve_icon(name: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    if name.starts_with('/') {
        let p = PathBuf::from(name);
        return p.is_file().then_some(p);
    }

    for (theme_dir, subdirs) in theme_search_dirs() {
        for sub in subdirs {
            for ext in ["png", "svg"] {
                let p = theme_dir.join(sub).join(format!("{name}.{ext}"));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }

    if let Ok(base) = BaseDirectories::new() {
        for root in std::iter::once(base.get_data_home()).chain(base.get_data_dirs()) {
            for sub in [
                "48x48/apps",
                "64x64/apps",
                "128x128/apps",
                "256x256/apps",
                "scalable/apps",
            ] {
                for ext in ["png", "svg"] {
                    let p = root.join(format!("icons/hicolor/{sub}/{name}.{ext}"));
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
            for ext in ["png", "svg"] {
                let p = root.join(format!("pixmaps/{name}.{ext}"));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn load_icon(name: &str, size: u32) -> Option<Vec<u8>> {
    thread_local! {
        static CACHE: RefCell<HashMap<(String, u32), Option<Vec<u8>>>> =
            RefCell::new(HashMap::new());
    }
    CACHE.with(|c| {
        if let Some(hit) = c.borrow().get(&(name.to_string(), size)) {
            return hit.clone();
        }
        let loaded = resolve_icon(name).and_then(|path| {
            let mut raw = if path.extension().and_then(|e| e.to_str()) == Some("svg") {
                render_svg(&path, size)?
            } else {
                let img = image::open(&path).ok()?;
                img.resize_exact(size, size, image::imageops::FilterType::Lanczos3)
                    .to_rgba8()
                    .into_raw()
            };
            for px in raw.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            Some(raw)
        });
        c.borrow_mut()
            .insert((name.to_string(), size), loaded.clone());
        loaded
    })
}

fn render_svg(path: &std::path::Path, size: u32) -> Option<Vec<u8>> {
    let data = std::fs::read(path).ok()?;
    let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    let sx = size as f32 / tree.size().width();
    let sy = size as f32 / tree.size().height();
    resvg::render(
        &tree,
        usvg::Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
    );
    Some(pixmap.take())
}
