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

use crate::entries::Entry;
use crate::font::measure_text_width;
use crate::renderer::{draw_icon, draw_text, fill_rect};
use crate::{config::Config, entries::fuzzy_score_multi};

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
    pub(crate) icons: std::collections::HashMap<String, Option<Vec<u8>>>,
    pub(crate) fonts: crate::font::Fonts,
    pub(crate) held: Option<Keysym>,
    pub(crate) held_since: Option<std::time::Instant>,
    pub(crate) last_repeat: Option<std::time::Instant>,
    pub(crate) held_utf8: Option<String>,
    pub(crate) mode: String,
}

impl App {
    fn refilter(&mut self) {
        let q = self.query.to_lowercase();
        let mut scored: Vec<(usize, f64)> = self
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| (i, fuzzy_score_multi(&q, &e.name.to_lowercase())))
            .filter(|(_, s)| *s > -1e8)
            .collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        self.filtered = scored.into_iter().map(|(i, _)| i).collect();
        self.selected = 0;
        self.scroll = 0;
    }

    fn apply_key(&mut self, keysym: Keysym, utf8: Option<&str>) {
        match keysym {
            Keysym::Escape => {
                self.exit = true;
                return;
            }
            Keysym::Return | Keysym::KP_Enter => {
                if let Some(&idx) = self.filtered.get(self.selected) {
                    self.launch_exec = Some(self.entries[idx].exec.clone());
                }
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

    pub(crate) fn tick(&mut self) {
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
        eprintln!("FIRE keysym={:?} selected={}", self.held, self.selected);
        let utf8 = self.held_utf8.clone();
        self.apply_key(self.held.unwrap(), utf8.as_deref());
    }

    fn draw(&mut self) {
        let draw_start = std::time::Instant::now();
        let theme = self.config.load_theme().unwrap_or_default();
        eprintln!("draw took {:?}", draw_start.elapsed());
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
        // Search bar!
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

        // Lets try a status bar
        fill_rect(
            canvas,
            stride,
            self.config.style.search_padding,
            self.config.style.screen_height - 3 * self.config.style.status_bar_gap,
            self.config.style.screen_width as i32 - self.config.style.search_padding * 2,
            self.config.style.status_bar_height,
            self.config.style.radius_window,
            theme.status_bar_bg,
        );

        let shown = &self.mode;
        let pill_x = 2 * self.config.style.status_bar_pill_padding;
        let font_size = self.config.style.font_size_comment as f32;
        let text_width =
            measure_text_width(&shown, font_size, &self.fonts, self.config.style.font_bold);
        let pill_width = text_width + 2 * self.config.style.status_bar_pill_padding;
        let text_x = pill_x + (pill_width - text_width) / 2;

        fill_rect(
            canvas,
            stride,
            pill_x,
            self.config.style.screen_height - 3 * self.config.style.status_bar_gap,
            pill_width,
            self.config.style.status_bar_height,
            self.config.style.radius_window,
            theme.status_bar_pill,
        );

        draw_text(
            canvas,
            stride,
            text_x,
            self.config.style.screen_height - 3 * self.config.style.status_bar_gap,
            &shown,
            theme.status_bar_bg,
            font_size,
            self.config.style.screen_width,
            self.config.style.search_padding,
            &self.fonts,
            self.config.style.font_bold,
            255,
        );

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
            // App name!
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
                // Comment!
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
        _: Modifiers,
        _: smithay_client_toolkit::seat::keyboard::RawModifiers,
        _layout: u32,
    ) {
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
