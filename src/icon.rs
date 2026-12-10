use std::path::PathBuf;
use xdg::BaseDirectories;

pub fn resolve_icon(name: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    } else if name.starts_with("/") {
        return Some(PathBuf::from(name));
    } else {
        const SIZES: &[&str] = &[
            "16x16", "24x24", "32x32", "48x48", "64x64", "128x128", "256x256",
        ];
        const THEMES: &[&str] = &["hicolor", "Adwaita", "Humanity"];
        const CATEGORIES: &[&str] = &[
            "apps",
            "devices",
            "places",
            "categories",
            "mimetypes",
            "status",
            "actions",
        ];
        let base = BaseDirectories::new().ok()?;
        let dirs = std::iter::once(base.get_data_home()).chain(base.get_data_dirs());
        for dir in dirs {
            for size in SIZES {
                for theme in THEMES {
                    for category in CATEGORIES {
                        let p = dir.join(format!("icons/{theme}/{size}/{category}/{name}.png"));
                        if p.is_file() {
                            return Some(p);
                        }
                    }
                }
            }
            let p = dir.join(format!("icons/hicolor/scalable/apps/{name}.svg"));
            if p.is_file() {
                return Some(p);
            }
            for ext in ["png", "svg"] {
                let p = dir.join(format!("pixmaps/{name}.{ext}"));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        return None;
    }
}

pub fn load_icon(name: &str, size: u32) -> Option<Vec<u8>> {
    // let path = resolve_icon(name)?;
    let path = match resolve_icon(name) {
        Some(p) => p,
        None => {
            eprintln!("MISS: {name:?}");
            return None;
        }
    };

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
