use fontdue::{Font, FontSettings};
use std::path::PathBuf;

pub struct Fonts {
    pub regular: Font,
    pub bold: Font,
}

fn load_from_path(path: &std::path::Path) -> Option<Font> {
    let bytes = std::fs::read(path).ok()?;
    Font::from_bytes(bytes, FontSettings::default()).ok()
}

/// Walk the font dirs but only parse files whose *name* contains the
/// family (spaces stripped). That avoids parsing thousands of unrelated
/// fonts — the 1s cost in `load_system_fonts`.
fn find_by_family(family: &str, weight: &str) -> Option<Font> {
    let fam = family.to_lowercase().replace(' ', "");
    let mut dirs: Vec<PathBuf> = vec![
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/fonts"));
    }

    let mut stack = dirs;
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lname = name.to_lowercase();
            if !(lname.ends_with(".ttf") || lname.ends_with(".otf")) {
                continue;
            }
            if !lname.contains(&fam) {
                continue;
            }
            let weight_ok = if weight == "bold" {
                lname.contains("bold")
            } else {
                !lname.contains("bold") && !lname.contains("italic")
            };
            if weight_ok {
                if let Some(f) = load_from_path(&p) {
                    return Some(f);
                }
            }
        }
    }
    None
}

fn find_monospace(weight: &str) -> Option<Font> {
    find_by_family("mono", weight)
}

pub fn get_fonts(family: &str) -> Fonts {
    let load = |weight: &str| -> Font {
        find_by_family(family, weight)
            .or_else(|| find_monospace(weight))
            .expect("no font")
    };
    Fonts {
        regular: load("regular"),
        bold: load("bold"),
    }
}

pub fn measure_text_width(text: &str, size: f32, fonts: &Fonts, bold: bool) -> i32 {
    let font = if bold { &fonts.bold } else { &fonts.regular };
    let mut width = 0.0f32;
    for ch in text.chars() {
        let (metrics, _) = font.rasterize(ch, size);
        width += metrics.advance_width;
    }
    width.round() as i32
}
