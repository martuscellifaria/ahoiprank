use smithay_client_toolkit::{
    compositor::CompositorHandler,
    delegate_compositor, delegate_keyboard, delegate_layer, delegate_output, delegate_registry,
    delegate_seat, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers},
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
use crate::entries::{Entry, fuzzy_score_multi};
use crate::font::measure_text_width;
use crate::renderer::{draw_icon, draw_text, fill_rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Dotfiles,
    Scripts,
    Projects,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Normal, Mode::Dotfiles, Mode::Scripts, Mode::Projects];

    pub fn label(self) -> &'static str {
        match self {
            Mode::Normal => "1.NORMAL",
            Mode::Dotfiles => "2.DOTFILES",
            Mode::Scripts => "3.SCRIPTS",
            Mode::Projects => "4.PROJECTS",
        }
    }

    pub fn step(self, forward: bool) -> Self {
        let idx = Self::ALL.iter().position(|&m| m == self).unwrap_or(0);
        let len = Self::ALL.len();
        let next = if forward {
            (idx + 1) % len
        } else {
            (idx + len - 1) % len
        };
        Self::ALL[next]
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
    pub(crate) icons: std::collections::HashMap<String, Option<Vec<u8>>>,
    pub(crate) fonts: crate::font::Fonts,
    pub(crate) held: Option<Keysym>,
    pub(crate) held_since: Option<std::time::Instant>,
    pub(crate) last_repeat: Option<std::time::Instant>,
    pub(crate) held_utf8: Option<String>,
    pub(crate) mode: String,
    pub active_mode: Mode,
    pub mode_entries: [Vec<Entry>; 4],
    pub(crate) frecency: crate::frecency::Frecency,
    pub(crate) first_frame_drawn: bool,
    pub(crate) pending_icons: bool,
    pub(crate) alt_held: bool,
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
                    self.frecency.bump(self.active_mode.label(), &exec);
                    self.frecency.save();
                    self.launch_exec = Some(exec);
                    self.exit = true;
                } else if self.active_mode == Mode::Scripts {
                    if let Some(exec) =
                        crate::entries::save_and_build_script(&self.query, &self.config.terminal)
                    {
                        self.frecency.bump(self.active_mode.label(), &exec);
                        self.frecency.save();
                        self.launch_exec = Some(exec);
                        self.exit = true;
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
            for c in text.chars() {
                if !c.is_control() {
                    self.query.push(c);
                    changed = true;
                }
            }
            if changed {
                self.refilter();
                self.draw();
            }
        }
    }

    pub fn switch_mode(&mut self, forward: bool) {
        self.set_mode(self.active_mode.step(forward));
    }

    pub fn set_mode(&mut self, target: Mode) {
        if target == self.active_mode {
            return;
        }
        let idx = |mode: Mode| Mode::ALL.iter().position(|&m| m == mode).unwrap_or(0);

        std::mem::swap(
            &mut self.entries,
            &mut self.mode_entries[idx(self.active_mode)],
        );
        self.active_mode = target;
        std::mem::swap(
            &mut self.entries,
            &mut self.mode_entries[idx(self.active_mode)],
        );

        self.mode = self.active_mode.label().to_string();
        self.selected = 0;
        self.scroll = 0;
        self.refilter();
        self.draw();
    }

    pub(crate) fn tick(&mut self) {
        if self.pending_icons {
            self.pending_icons = false;
            self.draw();
            return;
        }

        const DELAY: std::time::Duration = std::time::Duration::from_millis(400);
        const RATE: std::time::Duration = std::time::Duration::from_millis(40);

        let (Some(_), Some(started), Some(last)) = (self.held, self.held_since, self.last_repeat)
        else {
            return;
        };
        let now = std::time::Instant::now();
        if now.duration_since(started) < DELAY {
            return;
        }
        if now.duration_since(last) < RATE {
            return;
        }
        self.last_repeat = Some(now);
        let utf8 = self.held_utf8.clone();
        self.apply_key(self.held.unwrap(), utf8.as_deref());
    }

    fn draw(&mut self) {
        let theme = &self.theme;
        let stride = self.config.style.screen_width as usize * 4;
        let (buffer, canvas) = self
            .pool
            .create_buffer(
                self.config.style.screen_width as i32,
                self.config.style.screen_height as i32,
                stride as i32,
                wl_shm::Format::Argb8888,
            )
            .expect("create_buffer");

        for px in canvas.chunks_exact_mut(4) {
            px.copy_from_slice(&theme.bg);
        }
        fill_rect(
            canvas,
            stride,
            0,
            0,
            self.config.style.screen_width as i32,
            self.config.style.screen_height as i32,
            self.config.style.radius_window,
            theme.border,
        );

        fill_rect(
            canvas,
            stride,
            self.config.style.border_width,
            self.config.style.border_width,
            self.config.style.screen_width as i32 - 2 * self.config.style.border_width,
            self.config.style.screen_height as i32 - 2 * self.config.style.border_width,
            (self.config.style.radius_window - self.config.style.border_width).max(0),
            theme.bg,
        );

        let search_h = (self.config.style.font_size_search as f32 * 0.4) as i32
            + 2 * self.config.style.search_padding;

        fill_rect(
            canvas,
            stride,
            self.config.style.search_padding,
            self.config.style.search_padding,
            self.config.style.screen_width as i32 - self.config.style.search_padding * 2,
            search_h,
            self.config.style.radius_window,
            theme.bg_input,
        );

        let shown = if self.query.is_empty() {
            "Search…".to_string()
        } else {
            self.query.clone()
        };
        let color = if self.query.is_empty() {
            theme.fg_dim
        } else {
            theme.fg
        };
        draw_text(
            canvas,
            stride,
            self.config.style.search_padding + 10,
            self.config.style.search_padding + search_h / 2
                - 3 * self.config.style.font_size_search / 4,
            &shown,
            color,
            self.config.style.font_size_search as f32,
            self.config.style.screen_width,
            self.config.style.search_padding,
            &self.fonts,
            self.config.style.font_bold,
            128,
        );
        if self.config.style.status_bar_visible {
            let bar_y = self.config.style.screen_height - 3 * self.config.style.status_bar_gap;
            let bar_h = self.config.style.status_bar_height;
            let pad = self.config.style.status_bar_pill_padding;
            let font_size = self.config.style.font_size_comment as f32;
            let text_y = bar_y + (bar_h / 2) - (font_size * 7.0 / 8.0) as i32;
            fill_rect(
                canvas,
                stride,
                self.config.style.search_padding,
                bar_y,
                self.config.style.screen_width - self.config.style.search_padding * 2,
                bar_h,
                self.config.style.radius_window,
                theme.status_bar_bg,
            );
            match self.config.style.status_bar_style.as_str() {
                "vim" => {
                    let shown = &self.mode;
                    let pill_x = 2 * pad;
                    let text_width = measure_text_width(
                        shown,
                        font_size,
                        &self.fonts,
                        self.config.style.font_bold,
                    );
                    let pill_width = text_width + 2 * pad;
                    let text_x = pill_x + (pill_width - text_width) / 2;
                    fill_rect(
                        canvas,
                        stride,
                        pill_x,
                        bar_y,
                        pill_width,
                        bar_h,
                        self.config.style.radius_window,
                        theme.status_bar_pill,
                    );
                    draw_text(
                        canvas,
                        stride,
                        text_x,
                        text_y,
                        shown,
                        theme.status_bar_bg,
                        font_size,
                        self.config.style.screen_width,
                        self.config.style.search_padding,
                        &self.fonts,
                        self.config.style.font_bold,
                        255,
                    );
                }
                _ => {
                    let mut cur_x = 2 * pad;
                    for mode in Mode::ALL {
                        let label = mode.label();
                        let text_width = measure_text_width(
                            label,
                            font_size,
                            &self.fonts,
                            self.config.style.font_bold,
                        );
                        let slot_width = text_width + 2 * pad;
                        let text_x = cur_x + (slot_width - text_width) / 2;
                        let is_active = mode == self.active_mode;
                        if is_active {
                            fill_rect(
                                canvas,
                                stride,
                                cur_x,
                                bar_y,
                                slot_width,
                                bar_h,
                                self.config.style.radius_window,
                                theme.status_bar_pill,
                            );
                        }
                        draw_text(
                            canvas,
                            stride,
                            text_x,
                            text_y,
                            label,
                            if is_active {
                                theme.status_bar_bg
                            } else {
                                theme.status_bar_fg
                            },
                            font_size,
                            self.config.style.screen_width,
                            self.config.style.search_padding,
                            &self.fonts,
                            self.config.style.font_bold,
                            255,
                        );
                        cur_x += slot_width;
                    }
                }
            }
        }
        let list_top = self.config.style.item_height + 2 * self.config.style.icon_spacing;
        let visible_rows =
            ((self.config.style.screen_height as i32 - list_top - self.config.style.search_padding)
                / self.config.style.item_height)
                .max(1) as usize;
        if self.selected < self.scroll {
            self.scroll = self.selected;
        }
        if self.selected >= self.scroll + visible_rows {
            self.scroll = self.selected + 1 - visible_rows;
        }
        if self.first_frame_drawn {
            let icon_size = self.config.style.icon_size as u32;
            for idx in self.filtered.iter().skip(self.scroll).take(visible_rows) {
                let icon_name = &self.entries[*idx].icon;
                if !self.icons.contains_key(icon_name) {
                    let loaded = crate::icon::load_icon(icon_name, icon_size);
                    self.icons.insert(icon_name.clone(), loaded);
                }
            }
        } else {
            self.first_frame_drawn = true;
            self.pending_icons = true;
        }
        for (row, idx) in self
            .filtered
            .iter()
            .enumerate()
            .skip(self.scroll)
            .take(visible_rows)
        {
            let y = list_top + (row - self.scroll) as i32 * self.config.style.item_height;
            if row == self.selected {
                fill_rect(
                    canvas,
                    stride,
                    self.config.style.search_padding,
                    y,
                    self.config.style.screen_width - self.config.style.search_padding * 2,
                    self.config.style.item_height,
                    self.config.style.radius_item,
                    theme.selection,
                );
            }
            let e = &self.entries[*idx];
            let icon_x = self.config.style.search_padding + 12;
            let icon_y = y + (self.config.style.item_height - self.config.style.icon_size) / 2;
            match self.icons.get(&e.icon).and_then(|o| o.as_ref()) {
                Some(bytes) => draw_icon(
                    canvas,
                    stride,
                    icon_x,
                    icon_y,
                    self.config.style.icon_size,
                    bytes,
                ),
                None => fill_rect(
                    canvas,
                    stride,
                    icon_x,
                    icon_y,
                    self.config.style.icon_size,
                    self.config.style.icon_size,
                    self.config.style.radius_item,
                    theme.fg_dim,
                ),
            }
            let text_x = self.config.style.search_padding
                + 12
                + self.config.style.icon_size
                + self.config.style.icon_spacing;
            draw_text(
                canvas,
                stride,
                text_x,
                y + self.config.style.item_height / 4 - self.config.style.font_size_title / 2,
                &e.name,
                theme.fg,
                self.config.style.font_size_title as f32,
                self.config.style.screen_width,
                self.config.style.search_padding,
                &self.fonts,
                self.config.style.font_bold,
                255,
            );
            if !e.comment.is_empty() {
                draw_text(
                    canvas,
                    stride,
                    text_x,
                    y + 3 * self.config.style.item_height / 4 - self.config.style.font_size_comment,
                    &e.comment,
                    theme.fg_dim,
                    self.config.style.font_size_comment as f32,
                    self.config.style.screen_width,
                    self.config.style.search_padding,
                    &self.fonts,
                    self.config.style.font_bold,
                    255,
                );
            }
        }
        if self.filtered.is_empty() {
            draw_text(
                canvas,
                stride,
                self.config.style.search_padding + 12,
                list_top + self.config.style.item_height / 2
                    - self.config.style.font_size_comment / 2,
                "No matches",
                theme.fg,
                self.config.style.font_size_comment as f32,
                self.config.style.screen_width,
                self.config.style.search_padding,
                &self.fonts,
                self.config.style.font_bold,
                255,
            );
        }
        let s = self.layer.wl_surface();
        s.attach(Some(buffer.wl_buffer()), 0, 0);
        s.damage_buffer(
            0,
            0,
            self.config.style.screen_width as i32,
            self.config.style.screen_height as i32,
        );
        s.commit();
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
                self.held = None;
                self.held_utf8 = None;
                self.switch_mode(true);
                return;
            }
            Keysym::ISO_Left_Tab => {
                self.held = None;
                self.held_utf8 = None;
                self.switch_mode(false);
                return;
            }
            _ => {}
        }
        if self.alt_held {
            let target = match ev.keysym {
                Keysym::_1 => Some(Mode::Normal),
                Keysym::_2 => Some(Mode::Dotfiles),
                Keysym::_3 => Some(Mode::Scripts),
                Keysym::_4 => Some(Mode::Projects),
                _ => None,
            };
            if let Some(mode) = target {
                self.held = None;
                self.held_utf8 = None;
                self.set_mode(mode);
                return;
            }
        }

        self.held = match ev.keysym {
            Keysym::Escape | Keysym::Return | Keysym::KP_Enter => None,
            other => Some(other),
        };
        self.held_utf8 = ev.utf8.clone();
        let now = std::time::Instant::now();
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
        self.held = None;
        self.held_utf8 = None;
        self.held_since = None;
        self.last_repeat = None;
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        mods: Modifiers,
        _: smithay_client_toolkit::seat::keyboard::RawModifiers,
        _layout: u32,
    ) {
        self.alt_held = mods.alt;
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
