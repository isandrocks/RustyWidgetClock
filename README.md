# RustyWidgetClock 

A lightweight native Win32 clock widget built in Rust.

## What this already does

- Large digital clock (`HH:MM:SS`) with a transparent background
- Click-through window (does not block your desktop interaction)
- Stays at the bottom Z-order to behave like a background widget
- Hidden from taskbar / Alt-Tab (tool window style)
- Low CPU design: redraws once per second
- Startup integration via registry (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`)

## Build

```bash
cargo run
```

## Startup management

Enable start with Windows:

```bash
cargo run -- --install-startup
```

Disable start with Windows:

```bash
cargo run -- --uninstall-startup
```

## Roadmap

- Add config file for:
  - font size
  - color
  - position
  - 12h/24h format
- Add drag mode toggle (temporarily disable click-through)
- Add optional desktop-host attach mode for full wallpaper-widget behavior
- Add release profile flags (`lto`, `panic = abort`, `codegen-units = 1`) for a smaller binary
