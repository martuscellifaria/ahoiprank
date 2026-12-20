# AhoiPrank <img src="assets/ahoiprank.png" width="30" height="30" alt="icon">

[![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Wayland](https://img.shields.io/badge/Wayland-FFB71B?style=for-the-badge&logo=wayland&logoColor=black)](https://wayland.freedesktop.org/)

A developer-centered Wayland launcher that looks pretty out of the box.
It is written using the [Smithay Client Toolkit](https://github.com/Smithay/client-toolkit) and my motivations were to have no background daemon, like I did in [AhoiPlank](https://github.com/martuscellifaria/ahoiplank) and to start my first project in Rust. That means: The prank is like the plank, but in Rust for the love of the game.

Its features are:
- fuzzy search with frecency
- normal mode for launching desktop applications
- dotfiles mode for opening your dotfiles on your favorite terminal and terminal-based text editor
- projects mode for jumping to your projects containing a .git directory
- scripts mode for running custom scripts on a terminal
- startup times around 50 ms
- vim/tmux-style status bar, configurable.
- mode switcher with `Alt + index` or `Tab/Backtab`
- switch themes pressing `Ctrl + p` (for previous) or `Ctrl + n` for next, customizable through theme dotfiles under `XDG_CONFIG_HOME/ahoiprank/themes`.

## How to build

Your three options are `cargo`, `make` or `nix`.
