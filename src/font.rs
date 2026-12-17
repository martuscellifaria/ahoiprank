use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use std::cell::{Ref, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

#[derive(Clone)]
pub struct Glyph {
    pub width: i32,
    pub height: i32,
    pub xmin: i32,
    pub ymin: i32,
    pub advance: f32,
    pub bitmap: Vec<u8>,
}

#[derive(Hash, Eq, PartialEq, Clone, Copy)]
pub struct GlyphKey {
    pub ch: char,
    pub size: u32,
}

#[derive(Clone, Copy)]
pub struct LineMetrics {
    pub ascent: f32,
    pub descent: f32,
}

struct FontFace {
    font: FontVec,
    cache: RefCell<HashMap<GlyphKey, Glyph>>,
    metrics: LineMetrics,
}

impl FontFace {
    fn new(font: FontVec) -> Self {
        let scaled = font.as_scaled(em_scale(&font, 16.0));
        let metrics = LineMetrics {
            ascent: scaled.ascent(),
            descent: scaled.descent(),
        };
        Self {
            font,
            cache: RefCell::new(HashMap::new()),
            metrics,
        }
    }

    fn glyph(&self, ch: char, size: f32) -> Ref<'_, Glyph> {
        let key = GlyphKey {
            ch,
            size: (size * 100.0).round() as u32,
        };
        if !self.cache.borrow().contains_key(&key) {
            let scale = em_scale(&self.font, size);
            let scaled = self.font.as_scaled(scale);
            let gid = scaled.glyph_id(ch);
            let advance = scaled.h_advance(gid);
            let entry = if let Some(outlined) = self.font.outline_glyph(gid.with_scale(scale)) {
                let bounds = outlined.px_bounds();
                let width = bounds.width().ceil().max(0.0) as usize;
                let height = bounds.height().ceil().max(0.0) as usize;
                let mut bitmap = vec![0u8; width * height];
                outlined.draw(|x, y, cov| {
                    let idx = (y as usize) * width + (x as usize);
                    if idx < bitmap.len() {
                        bitmap[idx] = (cov * 255.0).round().clamp(0.0, 255.0) as u8;
                    }
                });
                Glyph {
                    width: width as i32,
                    height: height as i32,
                    xmin: bounds.min.x.floor() as i32,
                    ymin: (-bounds.max.y).floor() as i32,
                    advance,
                    bitmap,
                }
            } else {
                Glyph {
                    width: 0,
                    height: 0,
                    xmin: 0,
                    ymin: 0,
                    advance,
                    bitmap: Vec::new(),
                }
            };
            self.cache.borrow_mut().insert(key, entry);
        }
        Ref::map(self.cache.borrow(), |m| &m[&key])
    }
}

pub struct Fonts {
    regular: FontFace,
    bold: Option<FontFace>,
}

impl Fonts {
    pub fn glyph(&self, ch: char, size: f32, bold: bool) -> Ref<'_, Glyph> {
        let face = if bold {
            self.bold.as_ref().unwrap_or(&self.regular)
        } else {
            &self.regular
        };
        face.glyph(ch, size)
    }
}

fn em_scale(font: &FontVec, px_size: f32) -> PxScale {
    let height = font.height_unscaled();
    let upm = font.units_per_em().unwrap_or(height);
    PxScale::from(px_size * (height / upm))
}

fn fc_match(pattern: &str) -> Option<PathBuf> {
    let out = Command::new("fc-match")
        .args(["-f", "%{file}", pattern])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8(out.stdout).ok()?;
    let s = s.trim();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s))
    }
}

fn load_font_file(path: &PathBuf) -> Option<FontVec> {
    let bytes = std::fs::read(path).ok()?;
    FontVec::try_from_vec(bytes).ok()
}

pub fn get_fonts(family: &str) -> Fonts {
    let direct = PathBuf::from(family);
    let reg_path = if direct.is_file() {
        Some(direct)
    } else {
        fc_match(family).or_else(|| fc_match("monospace"))
    }
    .expect("failed to resolve configured font and monospace fallback");

    let regular_font = load_font_file(&reg_path)
        .or_else(|| fc_match("monospace").and_then(|p| load_font_file(&p)))
        .expect("failed to load configured font and monospace fallback");

    let bold = fc_match(&format!("{family}:bold"))
        .filter(|p| p != &reg_path)
        .and_then(|p| load_font_file(&p))
        .map(FontFace::new);

    Fonts {
        regular: FontFace::new(regular_font),
        bold,
    }
}

pub fn measure_text_width(text: &str, size: f32, fonts: &Fonts, bold: bool) -> i32 {
    let mut width = 0.0f32;
    for ch in text.chars() {
        width += fonts.glyph(ch, size, bold).advance;
    }
    width.round() as i32
}

pub fn line_metrics(fonts: &Fonts, bold: bool) -> LineMetrics {
    if bold {
        fonts.bold.as_ref().unwrap_or(&fonts.regular).metrics
    } else {
        fonts.regular.metrics
    }
}
