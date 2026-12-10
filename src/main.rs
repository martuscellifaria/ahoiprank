use std::time::Duration;

use calloop::{
    EventLoop,
    signals::{Signal, Signals},
};
use smithay_client_toolkit::{
    compositor::CompositorState,
    output::OutputState,
    registry::RegistryState,
    seat::SeatState,
    shell::{
        WaylandSurface,
        wlr_layer::{KeyboardInteractivity, Layer, LayerShell},
    },
    shm::{Shm, slot::SlotPool},
};
use wayland_client::{Connection, globals::registry_queue_init};

mod app;
mod config;
mod entries;
mod font;
mod icon;
mod launcher;
mod renderer;
mod ui;

use app::App;
use config::Config;
use entries::load_entries;
use launcher::launch;

use crate::font::Fonts;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env().expect("wayland");
    let (globals, event_queue) = registry_queue_init::<App>(&conn).expect("registry");
    let qh = event_queue.handle();

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor");
    let layer_shell = LayerShell::bind(&globals, &qh).expect("wlr-layer-shell");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm");
    let seat = SeatState::new(&globals, &qh);

    let config = Config::load().unwrap_or_else(|e| {
        eprintln!("config load failed ({e}), using defaults");
        Config::default()
    });
    config.load_theme()?;
    let entries = load_entries();
    let icons: std::collections::HashMap<String, Option<Vec<u8>>> = entries
        .iter()
        .map(|e| {
            (
                e.icon.clone(),
                icon::load_icon(&e.icon, config.style.icon_size as u32),
            )
        })
        .collect();
    let ok = icons.values().filter(|v| v.is_some()).count();
    eprintln!("icons loaded: {ok} / {}", icons.len());
    let filtered: Vec<usize> = (0..entries.len()).collect();

    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("demo"), None);
    layer.set_size(
        config.style.screen_width as u32,
        config.style.screen_height as u32,
    );
    layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    layer.set_exclusive_zone(-1);

    let pool = SlotPool::new(
        (config.style.screen_width * config.style.screen_height * 4) as usize,
        &shm,
    )
    .expect("slot pool");
    let fonts = font::get_fonts(&config.style.font_family);

    let mut app = App {
        registry: RegistryState::new(&globals),
        output: OutputState::new(&globals, &qh),
        seat,
        shm,
        pool,
        layer,
        entries,
        icons,
        filtered,
        query: String::new(),
        selected: 0,
        scroll: 0,
        kb: None,
        configured: false,
        exit: false,
        launch_exec: None,
        config,
        fonts,
    };

    app.layer.commit();

    let mut event_loop: EventLoop<App> = EventLoop::try_new().unwrap();

    event_loop
        .handle()
        .insert_source(
            Signals::new(&[Signal::SIGINT, Signal::SIGTERM]).unwrap(),
            |_, _, app: &mut App| {
                app.exit = true;
            },
        )
        .unwrap();

    calloop_wayland_source::WaylandSource::new(conn, event_queue)
        .insert(event_loop.handle())
        .unwrap();

    eprintln!("entering loop");
    while !app.exit {
        event_loop
            .dispatch(Some(Duration::from_millis(500)), &mut app)
            .unwrap();
    }
    eprintln!("loop exited");

    if let Some(exec) = app.launch_exec.take() {
        launch(&exec);
    }
    return Ok(());
}
