use std::collections::HashMap;
use std::time::{Duration, Instant};

use smithay_client_toolkit::{
    compositor::CompositorHandler,
    delegate_compositor, delegate_keyboard, delegate_layer, delegate_output, delegate_registry,
    delegate_seat, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
    },
    shell::{
        WaylandSurface,
        wlr_layer::{
            KeyboardInteractivity, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use wayland_client::{
    Connection, QueueHandle,
    protocol::{wl_keyboard, wl_output, wl_seat, wl_shm, wl_surface},
};

use crate::config::{Config, Theme};
use crate::entries::{Entry, fuzzy_score_multi, save_and_build_script};
use crate::font::{Fonts, measure_text_width};
use crate::frecency::Frecency;
use crate::icon::load_icon;
use crate::renderer::{draw_icon, draw_text, fill_rect};

const REPEAT_DELAY: Duration = Duration::from_millis(400);
const REPEAT_RATE: Duration = Duration::from_millis(40);
const ROW_INNER_PAD: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Normal = 0,
    Dotfiles = 1,
    Scripts = 2,
    Projects = 3,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Normal, Mode::Dotfiles, Mode::Scripts, Mode::Projects];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Normal => "1.NORMAL",
            Mode::Dotfiles => "2.DOTFILES",
            Mode::Scripts => "3.SCRIPTS",
            Mode::Projects => "4.PROJECTS",
        }
    }

    pub fn step(self, forward: bool) -> Self {
        let len = Self::ALL.len();
        let next = if forward {
            (self.index() + 1) % len
        } else {
            (self.index() + len - 1) % len
        };
        Self::ALL[next]
    }

    fn from_alt_key(keysym: Keysym) -> Option<Self> {
        match keysym {
            Keysym::_1 => Some(Mode::Normal),
            Keysym::_2 => Some(Mode::Dotfiles),
            Keysym::_3 => Some(Mode::Scripts),
            Keysym::_4 => Some(Mode::Projects),
            _ => None,
        }
    }
    fn from_ctrl_key(keysym: Keysym) -> Option<bool> {
        match keysym {
            Keysym::Right | Keysym::rightarrow => Some(true),
            Keysym::Left | Keysym::leftarrow => Some(false),
            _ => None,
        }
    }
}

struct DrawCtx<'a> {
    config: &'a Config,
    theme: &'a Theme,
    fonts: &'a Fonts,
    icons: &'a HashMap<String, Option<Vec<u8>>>,
    entries: &'a [Entry],
    filtered: &'a [usize],
    query: &'a str,
    selected: usize,
    scroll: usize,
    active_mode: Mode,
}

impl<'a> DrawCtx<'a> {
    fn draw_label(
        &self,
        canvas: &mut [u8],
        stride: usize,
        x: i32,
        y: i32,
        text: &str,
        color: [u8; 4],
        size: f32,
        opacity: u32,
    ) {
        draw_text(
            canvas,
            stride,
            x,
            y,
            text,
            color,
            size,
            self.config.style.screen_width,
            self.config.style.search_padding,
            self.fonts,
            self.config.style.font_bold,
            opacity,
        );
    }

    fn draw_frame(&self, canvas: &mut [u8], stride: usize) {
        let style = &self.config.style;
        let theme = self.theme;

        for px in canvas.chunks_exact_mut(4) {
            px.copy_from_slice(&theme.bg);
        }
        fill_rect(
            canvas,
            stride,
            0,
            0,
            style.screen_width,
            style.screen_height,
            style.radius_window,
            theme.border,
        );
        fill_rect(
            canvas,
            stride,
            style.border_width,
            style.border_width,
            style.screen_width - 2 * style.border_width,
            style.screen_height - 2 * style.border_width,
            (style.radius_window - style.border_width).max(0),
            theme.bg,
        );
    }

    fn draw_search_bar(&self, canvas: &mut [u8], stride: usize) {
        let style = &self.config.style;
        let search_h = (style.font_size_search as f32 * 0.4) as i32 + 2 * style.search_padding;

        fill_rect(
            canvas,
            stride,
            style.search_padding,
            style.search_padding,
            style.screen_width - style.search_padding * 2,
            search_h,
            style.radius_window,
            self.theme.bg_input,
        );

        let (shown, color) = if self.query.is_empty() {
            ("Search…", self.theme.fg_dim)
        } else {
            (self.query, self.theme.fg)
        };
        let text_y = style.search_padding + search_h / 2 - 3 * style.font_size_search / 4;
        self.draw_label(
            canvas,
            stride,
            style.search_padding + 10,
            text_y,
            shown,
            color,
            style.font_size_search as f32,
            128,
        );
    }

    fn draw_status_bar(&self, canvas: &mut [u8], stride: usize) {
        let style = &self.config.style;
        if !style.status_bar_visible {
            return;
        }

        let bar_y = style.screen_height - 3 * style.status_bar_gap;
        let bar_h = style.status_bar_height;
        let pad = style.status_bar_pill_padding;
        let font_size = style.font_size_comment as f32;
        let text_y = bar_y + (bar_h / 2) - (font_size * 7.0 / 8.0) as i32;

        fill_rect(
            canvas,
            stride,
            style.search_padding,
            bar_y,
            style.screen_width - style.search_padding * 2,
            bar_h,
            style.radius_window,
            self.theme.status_bar_bg,
        );

        let mut cur_x = 2 * pad;
        let items: &[Mode] = if style.status_bar_style == "vim" {
            std::slice::from_ref(&self.active_mode)
        } else {
            &Mode::ALL
        };

        for &mode in items {
            let label = mode.label();
            let text_w = measure_text_width(label, font_size, self.fonts, style.font_bold);
            let slot_w = text_w + 2 * pad;
            let text_x = cur_x + (slot_w - text_w) / 2;
            let is_active = mode == self.active_mode;

            if is_active {
                fill_rect(
                    canvas,
                    stride,
                    cur_x,
                    bar_y,
                    slot_w,
                    bar_h,
                    style.radius_window,
                    self.theme.status_bar_pill,
                );
            }
            let fg = if is_active {
                self.theme.status_bar_bg
            } else {
                self.theme.status_bar_fg
            };
            self.draw_label(canvas, stride, text_x, text_y, label, fg, font_size, 255);
            cur_x += slot_w;
        }
    }

    fn draw_entries(&self, canvas: &mut [u8], stride: usize, list_top: i32, visible_rows: usize) {
        let style = &self.config.style;
        let theme = self.theme;

        if self.filtered.is_empty() {
            let empty_y = list_top + style.item_height / 2 - style.font_size_comment / 2;
            self.draw_label(
                canvas,
                stride,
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

        for (row, &idx) in self
            .filtered
            .iter()
            .enumerate()
            .skip(self.scroll)
            .take(visible_rows)
        {
            let y = list_top + (row - self.scroll) as i32 * style.item_height;
            if row == self.selected {
                fill_rect(
                    canvas,
                    stride,
                    style.search_padding,
                    y,
                    style.screen_width - style.search_padding * 2,
                    style.item_height,
                    style.radius_item,
                    theme.selection,
                );
            }

            let entry = &self.entries[idx];
            let icon_y = y + (style.item_height - style.icon_size) / 2;
            match self.icons.get(&entry.icon).and_then(Option::as_deref) {
                Some(bytes) => draw_icon(canvas, stride, icon_x, icon_y, style.icon_size, bytes),
                None => fill_rect(
                    canvas,
                    stride,
                    icon_x,
                    icon_y,
                    style.icon_size,
                    style.icon_size,
                    style.radius_item,
                    theme.fg_dim,
                ),
            }

            let title_y = y + style.item_height / 4 - style.font_size_title / 2;
            self.draw_label(
                canvas,
                stride,
                text_x,
                title_y,
                &entry.name,
                theme.fg,
                style.font_size_title as f32,
                255,
            );

            if !entry.comment.is_empty() {
                let comment_y = y + 3 * style.item_height / 4 - style.font_size_comment;
                self.draw_label(
                    canvas,
                    stride,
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
}

pub struct App {
    pub(crate) registry: RegistryState,
    pub(crate) output: OutputState,
    pub(crate) seat: SeatState,
    pub(crate) shm: Shm,
    pub(crate) pool: SlotPool,
    pub(crate) layer: LayerSurface,
    pub(crate) entries: Vec<Entry>,
    pub(crate) filtered: Vec<usize>,
    pub(crate) query: String,
    pub(crate) selected: usize,
    pub(crate) scroll: usize,
    pub(crate) kb: Option<wl_keyboard::WlKeyboard>,
    pub(crate) configured: bool,
    pub(crate) exit: bool,
    pub(crate) launch_exec: Option<String>,
    pub(crate) config: Config,
    pub(crate) theme: Theme,
    pub(crate) icons: HashMap<String, Option<Vec<u8>>>,
    pub(crate) fonts: Fonts,
    pub(crate) held: Option<Keysym>,
    pub(crate) held_since: Option<Instant>,
    pub(crate) last_repeat: Option<Instant>,
    pub(crate) held_utf8: Option<String>,
    pub(crate) mode: String,
    pub active_mode: Mode,
    pub mode_entries: [Vec<Entry>; 4],
    pub(crate) frecency: Frecency,
    pub(crate) first_frame_drawn: bool,
    pub(crate) pending_icons: bool,
    pub(crate) alt_held: bool,
    pub(crate) ctrl_held: bool,
    pub(crate) themes: Vec<String>,
    pub(crate) theme_idx: usize,
}

impl App {
    pub(crate) fn refilter(&mut self) {
        let q = self.query.trim().to_lowercase();
        let mode = self.active_mode.label();

        if q.is_empty() {
            let mut idxs: Vec<usize> = (0..self.entries.len()).collect();
            idxs.sort_by(|&a, &b| {
                let ea = &self.entries[a];
                let eb = &self.entries[b];
                let fa = self.frecency.score(mode, &ea.exec);
                let fb = self.frecency.score(mode, &eb.exec);
                fb.total_cmp(&fa)
                    .then_with(|| ea.name.to_lowercase().cmp(&eb.name.to_lowercase()))
            });
            self.filtered = idxs;
        } else {
            let mut scored: Vec<(usize, f64, f64)> = self
                .entries
                .iter()
                .enumerate()
                .filter_map(|(i, e)| {
                    let s = fuzzy_score_multi(&q, &e.name.to_lowercase());
                    (s > -1e8).then(|| (i, s, self.frecency.score(mode, &e.exec)))
                })
                .collect();
            scored.sort_by(|a, b| {
                b.1.total_cmp(&a.1)
                    .then_with(|| b.2.total_cmp(&a.2))
                    .then_with(|| {
                        self.entries[a.0]
                            .name
                            .to_lowercase()
                            .cmp(&self.entries[b.0].name.to_lowercase())
                    })
            });
            self.filtered = scored.into_iter().map(|(i, _, _)| i).collect();
        }

        self.selected = 0;
        self.scroll = 0;
    }

    pub fn switch_mode(&mut self, forward: bool) {
        self.set_mode(self.active_mode.step(forward));
    }

    pub fn set_mode(&mut self, target: Mode) {
        if target == self.active_mode {
            return;
        }
        std::mem::swap(
            &mut self.entries,
            &mut self.mode_entries[self.active_mode.index()],
        );
        self.active_mode = target;
        std::mem::swap(
            &mut self.entries,
            &mut self.mode_entries[self.active_mode.index()],
        );

        self.mode = self.active_mode.label().to_string();
        self.selected = 0;
        self.scroll = 0;
        self.refilter();
        self.draw();
    }

    pub fn cycle_theme(&mut self, forward: bool) {
        if self.themes.is_empty() {
            return;
        }
        let len = self.themes.len();
        self.theme_idx = if forward {
            (self.theme_idx + 1) % len
        } else {
            (self.theme_idx + len - 1) % len
        };
        let name = self.themes[self.theme_idx].clone();

        match Theme::load(&name) {
            Ok(t) => {
                self.config.theme = name;
                self.theme = t;
                self.config.save();
            }
            Err(e) => eprintln!("theme load failed for {name}: {e}"),
        }
        self.draw();
    }

    pub(crate) fn tick(&mut self) {
        if self.pending_icons {
            self.pending_icons = false;
            self.draw();
            return;
        }

        let (Some(keysym), Some(started), Some(last)) =
            (self.held, self.held_since, self.last_repeat)
        else {
            return;
        };
        let now = Instant::now();
        if now.duration_since(started) < REPEAT_DELAY || now.duration_since(last) < REPEAT_RATE {
            return;
        }
        self.last_repeat = Some(now);
        let utf8 = self.held_utf8.clone();
        self.apply_key(keysym, utf8.as_deref());
    }

    fn finish_with_exec(&mut self, exec: String) {
        self.frecency.bump(self.active_mode.label(), &exec);
        self.frecency.save();
        self.launch_exec = Some(exec);
        self.exit = true;
    }

    fn clear_held_key(&mut self) {
        self.held = None;
        self.held_utf8 = None;
        self.held_since = None;
        self.last_repeat = None;
    }

    fn apply_key(&mut self, keysym: Keysym, utf8: Option<&str>) {
        match keysym {
            Keysym::Escape => {
                self.exit = true;
                return;
            }
            Keysym::BackSpace => {
                self.query.pop();
                self.refilter();
                self.draw();
                return;
            }
            Keysym::Up => {
                if !self.filtered.is_empty() {
                    self.selected = self.selected.saturating_sub(1);
                }
                self.draw();
                return;
            }
            Keysym::Down => {
                if !self.filtered.is_empty() && self.selected + 1 < self.filtered.len() {
                    self.selected += 1;
                }
                self.draw();
                return;
            }
            Keysym::Return | Keysym::KP_Enter => {
                if let Some(&idx) = self.filtered.get(self.selected) {
                    let exec = self.entries[idx].exec.clone();
                    self.finish_with_exec(exec);
                } else if self.active_mode == Mode::Scripts {
                    if let Some(exec) = save_and_build_script(&self.query, &self.config.terminal) {
                        self.finish_with_exec(exec);
                    }
                } else {
                    self.exit = true;
                }
                return;
            }
            _ => {}
        }

        if let Some(text) = utf8 {
            let mut changed = false;
            for c in text.chars().filter(|c| !c.is_control()) {
                self.query.push(c);
                changed = true;
            }
            if changed {
                self.refilter();
                self.draw();
            }
        }
    }

    fn ensure_visible_icons(&mut self, visible_rows: usize) {
        if !self.first_frame_drawn {
            self.first_frame_drawn = true;
            self.pending_icons = true;
            return;
        }
        let icon_size = self.config.style.icon_size as u32;
        for &idx in self.filtered.iter().skip(self.scroll).take(visible_rows) {
            let icon_name = &self.entries[idx].icon;
            if !self.icons.contains_key(icon_name) {
                let loaded = load_icon(icon_name, icon_size);
                self.icons.insert(icon_name.clone(), loaded);
            }
        }
    }

    fn draw(&mut self) {
        let width = self.config.style.screen_width;
        let height = self.config.style.screen_height;
        let list_top = self.config.style.item_height + 2 * self.config.style.icon_spacing;
        let visible_rows = ((height - list_top - self.config.style.search_padding)
            / self.config.style.item_height)
            .max(1) as usize;
        if self.selected < self.scroll {
            self.scroll = self.selected;
        }
        if self.selected >= self.scroll + visible_rows {
            self.scroll = self.selected + 1 - visible_rows;
        }
        self.ensure_visible_icons(visible_rows);
        let stride = width as usize * 4;
        let (buffer, canvas) = self
            .pool
            .create_buffer(width, height, stride as i32, wl_shm::Format::Argb8888)
            .expect("create_buffer");
        let ctx = DrawCtx {
            config: &self.config,
            theme: &self.theme,
            fonts: &self.fonts,
            icons: &self.icons,
            entries: &self.entries,
            filtered: &self.filtered,
            query: &self.query,
            selected: self.selected,
            scroll: self.scroll,
            active_mode: self.active_mode,
        };
        ctx.draw_frame(canvas, stride);
        ctx.draw_search_bar(canvas, stride);
        ctx.draw_status_bar(canvas, stride);
        ctx.draw_entries(canvas, stride, list_top, visible_rows);
        let surface = self.layer.wl_surface();
        surface.attach(Some(buffer.wl_buffer()), 0, 0);
        surface.damage_buffer(0, 0, width, height);
        surface.commit();
    }
}
impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}
impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}
impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.exit = true;
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &LayerSurface,
        _: LayerSurfaceConfigure,
        _: u32,
    ) {
        self.configured = true;
        self.layer
            .set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        self.draw();
    }
}
impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        cap: Capability,
    ) {
        if cap == Capability::Keyboard && self.kb.is_none() {
            match self.seat.get_keyboard::<App, App>(qh, &seat, None) {
                Ok(kb) => {
                    eprintln!("keyboard bound");
                    self.kb = Some(kb);
                }
                Err(e) => eprintln!("keyboard bind failed: {e}"),
            }
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        cap: Capability,
    ) {
        if cap == Capability::Keyboard {
            if let Some(kb) = self.kb.take() {
                kb.release();
            }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}
impl KeyboardHandler for App {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        eprintln!("kb enter");
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
        eprintln!("kb leave");
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        ev: KeyEvent,
    ) {
        match ev.keysym {
            Keysym::Tab => {
                self.clear_held_key();
                self.switch_mode(true);
                return;
            }
            Keysym::ISO_Left_Tab => {
                self.clear_held_key();
                self.switch_mode(false);
                return;
            }
            _ => {}
        }
        if self.alt_held {
            if let Some(mode) = Mode::from_alt_key(ev.keysym) {
                self.clear_held_key();
                self.set_mode(mode);
                return;
            }
        }
        if self.ctrl_held {
            if let Some(forward) = Mode::from_ctrl_key(ev.keysym) {
                self.clear_held_key();
                self.cycle_theme(forward);
                return;
            }
        }
        self.held = match ev.keysym {
            Keysym::Escape | Keysym::Return | Keysym::KP_Enter => None,
            other => Some(other),
        };
        self.held_utf8 = ev.utf8.clone();
        let now = Instant::now();
        self.held_since = Some(now);
        self.last_repeat = Some(now);
        self.apply_key(ev.keysym, ev.utf8.as_deref());
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
        self.clear_held_key();
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        mods: Modifiers,
        _: RawModifiers,
        _layout: u32,
    ) {
        self.alt_held = mods.alt;
        self.ctrl_held = mods.ctrl;
    }
    fn repeat_key(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        kb: &wl_keyboard::WlKeyboard,
        time: u32,
        ev: KeyEvent,
    ) {
        self.press_key(conn, qh, kb, time, ev);
    }
}
impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
delegate_compositor!(App);
delegate_output!(App);
delegate_shm!(App);
delegate_layer!(App);
delegate_registry!(App);
delegate_seat!(App);
delegate_keyboard!(App);
impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}
