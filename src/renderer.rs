// use crate::font::glyph;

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
    size: f32, // was: scale: i32
    width: i32,
    pad: i32,
    bold: bool,
) {
    let fonts = crate::font::get_fonts();
    let font = if bold { &fonts.bold } else { &fonts.regular };
    let mut pen_x = x as f32;
    let baseline_y = y as f32 + size; // approx: y is top, push down by size

    for ch in text.chars() {
        let (metrics, bitmap) = font.rasterize(ch, size);
        if metrics.width > 0 && metrics.height > 0 {
            let gx = pen_x as i32 + metrics.xmin;
            let gy = baseline_y as i32 - metrics.ymin - metrics.height as i32;
            for row in 0..metrics.height {
                for col in 0..metrics.width {
                    let cov = bitmap[row * metrics.width + col];
                    if cov == 0 {
                        continue;
                    }
                    // blend coverage as alpha over dst
                    let a = cov as u32;
                    // tint px with coverage
                    let src = [
                        (px[0] as u32 * a / 255) as u8,
                        (px[1] as u32 * a / 255) as u8,
                        (px[2] as u32 * a / 255) as u8,
                        255,
                    ];
                    blend(buf, stride, gx + col as i32, gy + row as i32, src);
                }
            }
        }
        pen_x += metrics.advance_width;
        if pen_x > (width - pad) as f32 {
            break;
        }
    }
}

// pub fn draw_text(
//     buf: &mut [u8],
//     stride: usize,
//     x: i32,
//     y: i32,
//     text: &str,
//     px: [u8; 4],
//     scale: i32,
//     width: i32,
//     pad: i32,
// ) {
//     let mut cx = x;
//     for ch in text.chars() {
//         let g = glyph(ch);
//         for (row, bits) in g.iter().enumerate() {
//             for col in 0..5 {
//                 if bits & (1 << (4 - col)) != 0 {
//                     fill_rect(
//                         buf,
//                         stride,
//                         cx + col as i32 * scale,
//                         y + row as i32 * scale,
//                         scale,
//                         scale,
//                         0,
//                         px,
//                     );
//                 }
//             }
//         }
//         cx += 6 * scale;
//         if cx > width as i32 - pad {
//             break;
//         }
//     }
// }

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
