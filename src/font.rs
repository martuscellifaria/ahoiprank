use fontdue::{Font, FontSettings};

pub struct Fonts {
    pub regular: Font,
    pub bold: Font,
}

pub fn get_fonts(family: &str) -> Fonts {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();

    let load = |weight: fontdb::Weight| -> Font {
        let from_name = fontdb::Query {
            families: &[fontdb::Family::Name(family)],
            weight,
            ..Default::default()
        };
        let fallback = fontdb::Query {
            families: &[fontdb::Family::Monospace],
            weight,
            ..Default::default()
        };
        let id = db
            .query(&from_name)
            .or_else(|| db.query(&fallback))
            .expect("no font");
        let bytes = db
            .with_face_data(id, |data, _idx| data.to_vec())
            .expect("read font");
        return Font::from_bytes(bytes, FontSettings::default()).expect("fontdue parse");
    };

    return Fonts {
        regular: load(fontdb::Weight::NORMAL),
        bold: load(fontdb::Weight::BOLD),
    };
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
