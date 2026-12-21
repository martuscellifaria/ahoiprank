# AhoiPrank <img src="assets/ahoiprank.png" width="30" height="30" alt="icon">

[![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=orange)](https://www.rust-lang.org/)
[![Wayland](https://img.shields.io/badge/Wayland-123456?style=for-the-badge&logo=wayland&logoColor=black)](https://wayland.freedesktop.org/)

A developer-centered Wayland launcher that looks pretty out of the box.
It is written using the [Smithay Client Toolkit](https://github.com/Smithay/client-toolkit) and my motivations were to have no background daemon, like I did in [AhoiPlank](https://github.com/martuscellifaria/ahoiplank) and to start my first project in Rust. That means: The prank is like the plank, but in Rust for the love of the game.

Its features are:
- fuzzy search with frecency
- normal mode for launching desktop applications
- dotfiles mode for opening your dotfiles on your favorite terminal and terminal-based text editor
- projects mode for jumping to your projects containing a .git directory
- scripts mode for running custom scripts on a terminal
- startup times around 50 ms
- vim/tmux-style status bar, configurable
- mode switcher with `Alt + index` or `Tab/Backtab`
- switch themes pressing `Ctrl + p` (for previous) or `Ctrl + n` for next, customizable through theme dotfiles under `$XDG_CONFIG_HOME/ahoiprank/themes`.

Currently tested on `sway` and `hyprland`, but should work on other Wayland compositors as well.
Distros tested were Ubuntu 26.04 and Arch Linux, both on x86_64 and aarch64.

## Motivation
I do C++ professionally for more than a decade and wanted to try Rust. I did some Rust back and forth at least since 2020 but did not went far on it. This is my new try to stick with it for a while.

I recently created `ahoiplank` as an usecase for my C++ scaffolfing tool called `ahoicpp.nvim` (you are seeing a pattern for branding here!). I did it using Qt 6 and was pretty cool. I am daily driving it and so on. However, one thing that annoyed me is that it needs a daemon to compensate the overhead of loading Qt libraries (then I saw it is also the same with GTK). The alternative was then either Cairo + Pango like `rofi`, or then try something different.

After a couple of weeks doing some research at the spare time, I gave some Rust libs a try. The only one I really enjoyed using whas this `Smithay`. It felt great, so I will do it all on top of it (and `Serde`, as well).

Since the main purpose here is to learn Rust, use of generative AI is only when I am lazy to search at the Rust book or I need to find libraries. I would use normally Google for this, but the search engines are unuseable these days.

## How to build

Your three options are `cargo` (for building and running), `make` (for installing) or `nix` (for building/installing/running from the flake.nix). That means:

```bash
cargo build
cargo run
```

```bash
make
```

```bash
nix build .#
nix profile add .#
```

### Install with `nix` without cloning

If you use Nix (as package manager or as NixOS with flakes enabled), the flake in this repo builds and runs `ahoiprank` with no host dependencies:

```bash
nix run github:martuscellifaria/ahoiprank
```

Or install it permanently:

```bash
nix profile add github:martuscellifaria/ahoiprank
```


## Running `ahoiprank`

If you run `ahoiprank` at the command line, it will start on the normal mode. It is just a classic `dmenu`, like `rofi`, `wofi` and others do.

![ahoiprank normal mode](assets/ahoiprank-normal.png)

### Dotfiles mode

To manage your dotfiles, `ahoiprank` presents also a mode for it. It gets all listed and ready to open on your configured editor.

![ahoiprank dotfiles mode](assets/ahoiprank-dotfiles.png)

### Scripts mode

Scripts mode allows you to configure your own scripts and store them into `$XDG_CONFIG_HOME/ahoiprank/scripts.json`.
You can also run new scripts by just typing them into the search bar. If you add the flag --persistent before typing it, it will make the script run in a persistent terminal session.

![ahoiprank scripts mode](assets/ahoiprank-scripts.png)

### Projects mode

Ahoiprank projects mode summarizes all your .git repos and make them available to open into the configured editor.
![ahoiprank projects mode](assets/ahoiprank-projects.png)

## Customizing, other stuff and so on
A config file for `ahoiplank` looks like (see the `dotfiles` directory for more examples):

```json
{
  "text_editor": "nvim",
  "terminal": "alacritty",
  "style": {
    "screen_width": 640,
    "screen_height": 420,
    "vertical_position": "center",
    "status_bar_visible": true,
    "status_bar_height": 20,
    "status_bar_gap": 12,
    "status_bar_pill_padding": 14,
    "status_bar_style": "tmux",
    "layout_margin": 16,
    "layout_spacing": 12,
    "search_padding": 16,
    "item_height": 44,
    "item_padding": 12,
    "icon_size": 24,
    "icon_spacing": 10,
    "radius_window": 0,
    "radius_item": 0,
    "border_width": 0,
    "font_family": "Monospace",
    "font_size_search": 18,
    "font_size_title": 14,
    "font_size_comment": 13,
    "font_bold": true,
    "columns": 1
  },
  "theme": "gh_dark"
}
```

You can change mainly everything. The status bar style can be alternated through `tmux` and `vim` style. The theme reads from the `themes` directory.
For theme switching you can just press `Ctrl + p` for previous and `Ctrl + n` for next while running `ahoiprank`.
You can also add your themes to the directory.

I think that's it for now.

## License

This project is licensed under the Mozilla Public License 2.0 (MPL-2.0).
See the [LICENSE](LICENSE) file for the full text.
