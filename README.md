# Cosmic Shortcuts

A simple keyboard shortcuts viewer and editor for the **COSMIC** desktop (Pop!_OS 24.04+).

It shows COSMIC keyboard shortcuts grouped by category (similar to the official System76 shortcuts reference) and lets you add, edit, or remove **custom** shortcuts. Custom shortcuts are saved using COSMIC's native config (`cosmic-config`), so they are fully compatible with `cosmic-settings` and `cosmic-comp`.

## Features

- View shortcuts by category: Navigation, Move windows, Manage windows, Tiling, System, Accessibility, Custom.
- Search by action name or keybinding.
- Add custom command shortcuts (saved to `com.system76.CosmicSettings.Shortcuts` / `custom`).
- Edit or delete custom shortcut overrides.
- Reset custom overrides back to defaults.
- Open the native COSMIC Settings keyboard page for advanced editing/key-capture.
- Native libcosmic app (Wayland, COSMIC theme).

## How it works (COSMIC compatibility)

This app reads/writes the same config used by COSMIC Settings:

- System defaults: `/usr/share/cosmic/com.system76.CosmicSettings.Shortcuts/v1/defaults`
- User overrides: `~/.config/cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom`

This means changes are picked up by the COSMIC desktop and stay compatible with Pop!_OS / COSMIC updates.

## Build

### Dependencies (Pop!_OS / Ubuntu)

```bash
sudo apt install cargo rustc libxkbcommon-dev pkg-config libwayland-dev libegl-dev libgl-dev libinput-dev libudev-dev libdbus-1-dev libfontconfig-dev libfreetype-dev libssl-dev
```

> Note: COSMIC/libcosmic projects typically require a recent Rust toolchain. If your distro Rust is too old, install via rustup:
> `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`

### Run

```bash
cargo run --release
```

### Install (system-wide)

```bash
sudo just install
```

This installs the binary, desktop entry, icon, and AppStream metadata.

## Project layout

- `src/main.rs` - libcosmic GUI application.
- `src/shortcuts.rs` - cosmic-config load/save and shortcut categorization.
- `src/i18n.rs` - localization setup (Fluent).
- `resources/` - desktop file, icon, metainfo.

## License

GPL-3.0-only (matches COSMIC ecosystem conventions).
