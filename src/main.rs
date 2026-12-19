use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use calloop::{
    EventLoop,
    signals::{Signal, Signals},
};
use clap::Parser;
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
mod frecency;
mod icon;
mod launcher;
mod renderer;

use app::{App, Mode};
use config::{Config, Theme};
use entries::{load_dotfiles, load_entries, load_projects, load_scripts};
use launcher::launch;

#[derive(Parser, Debug)]
#[command(version, about)]
struct Args {
    #[arg(short, long)]
    query: Option<String>,

    #[arg(short, long)]
    verbose: bool,

    #[arg(long)]
    dotfiles: bool,

    #[arg(long)]
    scripts: bool,

    #[arg(long)]
    projects: bool,
}

fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    dir.join("ahoiprank.sock")
}

fn toggle_or_listen() -> Option<UnixListener> {
    let path = socket_path();
    if UnixStream::connect(&path).is_ok() {
        return None;
    }
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).ok()?;
    listener.set_nonblocking(true).ok()?;
    Some(listener)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    let args = Args::parse();
    let Some(ipc_listener) = toggle_or_listen() else {
        return Ok(());
    };

    let conn = Connection::connect_to_env().expect("wayland");
    let (globals, event_queue) = registry_queue_init::<App>(&conn).expect("registry");
    let qh = event_queue.handle();
    eprintln!("wayland init: {:?}", t0.elapsed());

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor");
    let layer_shell = LayerShell::bind(&globals, &qh).expect("wlr-layer-shell");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm");
    let seat = SeatState::new(&globals, &qh);
    eprintln!("globals bound: {:?}", t0.elapsed());

    let config = Config::load().unwrap_or_else(|e| {
        eprintln!("config load failed ({e}), using defaults");
        Config::default()
    });

    let themes = Theme::list_available().unwrap_or_default();
    let theme = config.load_theme()?;
    eprintln!("config: {:?}", t0.elapsed());
    let theme_idx = themes.iter().position(|t| t == &config.theme).unwrap_or(0);

    let normal_entries = load_entries();
    let dotfile_entries =
        load_dotfiles(&config.terminal, &config.text_editor).unwrap_or_else(|e| {
            eprintln!("dotfiles load failed: {e}");
            Vec::new()
        });
    let script_entries = load_scripts(&config.terminal).unwrap_or_else(|e| {
        eprintln!("scripts load failed: {e}");
        Vec::new()
    });

    let project_entries =
        load_projects(&config.terminal, &config.text_editor).unwrap_or_else(|e| {
            eprintln!("projects load failed: {e}");
            Vec::new()
        });
    eprintln!(
        "entries (normal={}, dotfiles={}, scripts={}, projects={}): {:?}",
        normal_entries.len(),
        dotfile_entries.len(),
        script_entries.len(),
        project_entries.len(),
        t0.elapsed()
    );

    let mut frecency = frecency::Frecency::load();
    frecency.prune(
        Mode::Normal.label(),
        normal_entries.iter().map(|e| e.exec.as_str()),
    );
    frecency.prune(
        Mode::Dotfiles.label(),
        dotfile_entries.iter().map(|e| e.exec.as_str()),
    );
    frecency.prune(
        Mode::Scripts.label(),
        script_entries.iter().map(|e| e.exec.as_str()),
    );
    frecency.prune(
        Mode::Projects.label(),
        project_entries.iter().map(|e| e.exec.as_str()),
    );

    let (active_mode, entries, mode_entries) = if args.projects {
        (
            Mode::Projects,
            project_entries,
            [normal_entries, dotfile_entries, script_entries, Vec::new()],
        )
    } else if args.scripts {
        (
            Mode::Scripts,
            script_entries,
            [normal_entries, dotfile_entries, Vec::new(), project_entries],
        )
    } else if args.dotfiles {
        (
            Mode::Dotfiles,
            dotfile_entries,
            [normal_entries, Vec::new(), script_entries, project_entries],
        )
    } else {
        (
            Mode::Normal,
            normal_entries,
            [Vec::new(), dotfile_entries, script_entries, project_entries],
        )
    };

    let icons = std::collections::HashMap::new();
    let filtered: Vec<usize> = (0..entries.len()).collect();
    let mode = active_mode.label();

    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("demo"), None);
    layer.set_size(
        config.style.screen_width as u32,
        config.style.screen_height as u32,
    );
    layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    layer.set_exclusive_zone(-1);
    eprintln!("layer setup: {:?}", t0.elapsed());

    let pool = SlotPool::new(
        (config.style.screen_width * config.style.screen_height * 4) as usize,
        &shm,
    )
    .expect("slot pool");
    eprintln!("pool: {:?}", t0.elapsed());

    let fonts = font::get_fonts(&config.style.font_family);
    eprintln!("fonts: {:?}", t0.elapsed());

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
        held: None,
        held_since: None,
        last_repeat: None,
        held_utf8: None,
        mode: mode.to_string(),
        active_mode,
        mode_entries,
        frecency,
        theme,
        first_frame_drawn: false,
        pending_icons: false,
        alt_held: false,
        ctrl_held: false,
        theme_idx,
        themes,
    };

    app.refilter();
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
    event_loop
        .handle()
        .insert_source(
            calloop::generic::Generic::new(
                ipc_listener,
                calloop::Interest::READ,
                calloop::Mode::Level,
            ),
            |_, listener, app: &mut App| {
                let _ = listener.accept();
                app.exit = true;
                Ok(calloop::PostAction::Remove)
            },
        )
        .unwrap();

    calloop_wayland_source::WaylandSource::new(conn, event_queue)
        .insert(event_loop.handle())
        .unwrap();

    let timer = calloop::timer::Timer::from_duration(Duration::from_millis(16));
    event_loop
        .handle()
        .insert_source(timer, |_, _, app: &mut App| {
            app.tick();
            calloop::timer::TimeoutAction::ToDuration(Duration::from_millis(16))
        })
        .unwrap();

    eprintln!("startup took {:?}", t0.elapsed());
    eprintln!("entering loop");
    while !app.exit {
        event_loop
            .dispatch(Some(Duration::from_millis(500)), &mut app)
            .unwrap();
    }
    let _ = std::fs::remove_file(socket_path());
    eprintln!("loop exited");

    if let Some(exec) = app.launch_exec.take() {
        launch(&exec);
    }
    Ok(())
}
