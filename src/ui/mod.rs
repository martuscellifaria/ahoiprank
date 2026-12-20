use std::collections::HashMap;

use crate::config::{Config, Theme};
use crate::entries::Entry;
use crate::font::{Fonts, measure_text_width};
use crate::mode::Mode;
use crate::renderer::{draw_icon, draw_text, fill_rect};

const ROW_INNER_PAD: i32 = 12;

pub struct Frame<'a> {
    pub config: &'a Config,
    pub theme: &'a Theme,
    pub fonts: &'a Fonts,
    pub icons: &'a HashMap<String, Option<Vec<u8>>>,
    pub entries: &'a [Entry],
    pub filtered: &'a [usize],
    pub query: &'a str,
    pub selected: usize,
    pub scroll: usize,
    pub active_mode: Mode,
    pub canvas: &'a mut [u8],
    pub stride: usize,
    pub list_top: i32,
    pub visible_rows: usize,
}

pub fn draw(frame: &mut Frame<'_>) {
    draw_frame(frame);
    draw_search_bar(frame);
    draw_status_bar(frame);
    draw_entries(frame);
}

fn draw_label(
    frame: &mut Frame<'_>,
    x: i32,
    y: i32,
    text: &str,
    color: [u8; 4],
    size: f32,
    opacity: u32,
) {
    draw_text(
        frame.canvas,
        frame.stride,
        x,
        y,
        text,
        color,
        size,
        frame.config.style.screen_width,
        frame.config.style.search_padding,
        frame.fonts,
        frame.config.style.font_bold,
        opacity,
    );
}

fn draw_frame(frame: &mut Frame<'_>) {
    let style = &frame.config.style;
    let theme = frame.theme;

    for px in frame.canvas.chunks_exact_mut(4) {
        px.copy_from_slice(&theme.bg);
    }
    fill_rect(
        frame.canvas,
        frame.stride,
        0,
        0,
        style.screen_width,
        style.screen_height,
        style.radius_window,
        theme.border,
    );
    fill_rect(
        frame.canvas,
        frame.stride,
        style.border_width,
        style.border_width,
        style.screen_width - 2 * style.border_width,
        style.screen_height - 2 * style.border_width,
        (style.radius_window - style.border_width).max(0),
        theme.bg,
    );
}

fn draw_search_bar(frame: &mut Frame<'_>) {
    let style = &frame.config.style;
    let search_h = (style.font_size_search as f32 * 0.4) as i32 + 2 * style.search_padding;

    fill_rect(
        frame.canvas,
        frame.stride,
        style.search_padding,
        style.search_padding,
        style.screen_width - style.search_padding * 2,
        search_h,
        style.radius_window,
        frame.theme.bg_input,
    );

    let (shown, color) = if frame.query.is_empty() {
        ("Search…", frame.theme.fg_dim)
    } else {
        (frame.query, frame.theme.fg)
    };
    let text_y = style.search_padding + search_h / 2 - 3 * style.font_size_search / 4;
    draw_label(
        frame,
        style.search_padding + 10,
        text_y,
        shown,
        color,
        style.font_size_search as f32,
        128,
    );
}

fn draw_status_bar(frame: &mut Frame<'_>) {
    let style = &frame.config.style;
    if !style.status_bar_visible {
        return;
    }

    let bar_y = style.screen_height - 3 * style.status_bar_gap;
    let bar_h = style.status_bar_height;
    let pad = style.status_bar_pill_padding;
    let font_size = style.font_size_comment as f32;
    let text_y = bar_y + (bar_h / 2) - (font_size * 7.0 / 8.0) as i32;

    fill_rect(
        frame.canvas,
        frame.stride,
        style.search_padding,
        bar_y,
        style.screen_width - style.search_padding * 2,
        bar_h,
        style.radius_window,
        frame.theme.status_bar_bg,
    );

    let active_mode = frame.active_mode;
    let items: &[Mode] = if style.status_bar_style == "vim" {
        std::slice::from_ref(&active_mode)
    } else {
        &Mode::ALL
    };

    let mut cur_x = 2 * pad;
    for &mode in items {
        let label = mode.label();
        let text_w = measure_text_width(label, font_size, frame.fonts, style.font_bold);
        let slot_w = text_w + 2 * pad;
        let text_x = cur_x + (slot_w - text_w) / 2;
        let is_active = mode == active_mode;

        if is_active {
            fill_rect(
                frame.canvas,
                frame.stride,
                cur_x,
                bar_y,
                slot_w,
                bar_h,
                style.radius_window,
                frame.theme.status_bar_pill,
            );
        }
        let fg = if is_active {
            frame.theme.status_bar_bg
        } else {
            frame.theme.status_bar_fg
        };
        draw_label(frame, text_x, text_y, label, fg, font_size, 255);
        cur_x += slot_w;
    }
}

fn draw_entries(frame: &mut Frame<'_>) {
    let style = &frame.config.style;
    let theme = frame.theme;

    if frame.filtered.is_empty() {
        let empty_y = frame.list_top + style.item_height / 2 - style.font_size_comment / 2;
        draw_label(
            frame,
            style.search_padding + ROW_INNER_PAD,
            empty_y,
            "No matches",
            theme.fg,
            style.font_size_comment as f32,
            255,
        );
        return;
    }

    let icon_x = style.search_padding + ROW_INNER_PAD;
    let text_x = icon_x + style.icon_size + style.icon_spacing;

    for (row, &idx) in frame
        .filtered
        .iter()
        .enumerate()
        .skip(frame.scroll)
        .take(frame.visible_rows)
    {
        let y = frame.list_top + (row - frame.scroll) as i32 * style.item_height;
        if row == frame.selected {
            fill_rect(
                frame.canvas,
                frame.stride,
                style.search_padding,
                y,
                style.screen_width - style.search_padding * 2,
                style.item_height,
                style.radius_item,
                theme.selection,
            );
        }

        let entry = &frame.entries[idx];
        let icon_y = y + (style.item_height - style.icon_size) / 2;
        match frame.icons.get(&entry.icon).and_then(Option::as_deref) {
            Some(bytes) => draw_icon(
                frame.canvas,
                frame.stride,
                icon_x,
                icon_y,
                style.icon_size,
                bytes,
            ),
            None => fill_rect(
                frame.canvas,
                frame.stride,
                icon_x,
                icon_y,
                style.icon_size,
                style.icon_size,
                style.radius_item,
                theme.fg_dim,
            ),
        }

        let title_y = y + style.item_height / 4 - style.font_size_title / 2;
        draw_label(
            frame,
            text_x,
            title_y,
            &entry.name,
            theme.fg,
            style.font_size_title as f32,
            255,
        );

        if !entry.comment.is_empty() {
            let comment_y = y + 3 * style.item_height / 4 - style.font_size_comment;
            draw_label(
                frame,
                text_x,
                comment_y,
                &entry.comment,
                theme.fg_dim,
                style.font_size_comment as f32,
                255,
            );
        }
    }
}
