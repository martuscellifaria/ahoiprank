use crate::font::{Fonts, line_metrics};

pub fn put(buf: &mut [u8], stride: usize, x: i32, y: i32, px: [u8; 4]) {
    if x < 0 || y < 0 {
        return;
    }
    let off = (y as usize) * stride + (x as usize) * 4;
    if off + 4 <= buf.len() {
        buf[off..off + 4].copy_from_slice(&px);
    }
}

pub fn blend(buf: &mut [u8], stride: usize, x: i32, y: i32, src: [u8; 4]) {
    if x < 0 || y < 0 {
        return;
    }
    let off = (y as usize) * stride + (x as usize) * 4;
    if off + 4 > buf.len() {
        return;
    }
    let dst = &mut buf[off..off + 4];
    let a = src[3] as u32;
    for i in 0..3 {
        let s = (src[i] as u32 * a) / 255;
        dst[i] = ((s + dst[i] as u32 * (255 - a) / 255) as u8).min(255);
    }
    dst[3] = 255;
}

pub fn fill_rect(
    buf: &mut [u8],
    stride: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: i32,
    px: [u8; 4],
) {
    if radius <= 0 {
        for dy in 0..h {
            for dx in 0..w {
                put(buf, stride, x + dx, y + dy, px);
            }
        }
        return;
    }
    let r = radius.min(w / 2).min(h / 2);
    fill_rect(buf, stride, x, y + r, w, h - 2 * r, 0, px);
    fill_rect(buf, stride, x + r, y, w - 2 * r, r, 0, px);
    fill_rect(buf, stride, x + r, y + h - r, w - 2 * r, r, 0, px);
    let corners = [
        (x + r, y + r),
        (x + w - r, y + r),
        (x + r, y + h - r),
        (x + w - r, y + h - r),
    ];
    for (cx, cy) in corners {
        for dy in -r..r {
            for dx in -r..r {
                if dx * dx + dy * dy <= r * r {
                    put(buf, stride, cx + dx, cy + dy, px);
                }
            }
        }
    }
}

pub fn draw_text(
    buf: &mut [u8],
    stride: usize,
    x: i32,
    y: i32,
    text: &str,
    px: [u8; 4],
    size: f32,
    width: i32,
    pad: i32,
    fonts: &Fonts,
    bold: bool,
    opacity: u32,
) {
    let lm = line_metrics(fonts, bold);
    let baseline = y as f32 + size / 2.0 + (lm.ascent - lm.descent) / 2.0;

    let mut pen_x = x as f32;
    for ch in text.chars() {
        let g = fonts.glyph(ch, size, bold);
        if g.width > 0 && g.height > 0 {
            let gx = pen_x as i32 + g.xmin;
            let gy = (baseline - g.ymin as f32) as i32 - g.height;
            for row in 0..g.height {
                for col in 0..g.width {
                    let cov = g.bitmap[(row * g.width + col) as usize];
                    if cov == 0 {
                        continue;
                    }
                    let a = (cov as u32 * opacity) / 255;
                    if a == 0 {
                        continue;
                    }
                    blend(
                        buf,
                        stride,
                        gx + col,
                        gy + row,
                        [px[0], px[1], px[2], a as u8],
                    );
                }
            }
        }
        pen_x += g.advance;
        if pen_x > (width - pad) as f32 {
            break;
        }
    }
}

pub fn draw_icon(buf: &mut [u8], stride: usize, x: i32, y: i32, size: i32, src: &[u8]) {
    for row in 0..size {
        for col in 0..size {
            let o = ((row * size + col) * 4) as usize;
            blend(
                buf,
                stride,
                x + col,
                y + row,
                [src[o], src[o + 1], src[o + 2], src[o + 3]],
            );
        }
    }
}
