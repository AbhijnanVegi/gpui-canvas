# gpui-canvas

A local-first infinite canvas whiteboard and diagram tool built with Rust and [GPUI](https://gpui.rs) (`gpui` 0.3 / `gpui_platform` 0.3).

## Features (Weekend MVP)

- **Infinite canvas:** Pan with middle-drag, `Space` + left-drag, or scroll/trackpad; zoom centered on cursor with `Ctrl+scroll` or `+` / `-` / `0`. Adaptive dot grid with subtle origin crosshair.
- **Minimal toolset (floating toolbar + keyboard shortcuts):**
  - `V` / `1` — **Select / Move**: click to select, drag to move, `Delete`/`Backspace` to delete, double-click (or `Enter`) on text to edit inline, `Esc` to clear.
  - `R` / `2` — **Rectangle** (hold `Shift` for square)
  - `E` / `3` — **Ellipse** (hold `Shift` for circle)
  - `P` / `4` — **Freehand pen** (smoothed quadratic polyline)
  - `A` / `5` — **Arrow / Line** (hold `Shift` to snap to 45°, toggle arrowhead in style bar)
  - `T` / `6` — **Text label** (click anywhere to place and type inline; `Enter` adds a newline, `Ctrl+Enter` or `Esc` or click away commits)
- **Styling & history:** 6 stroke colors, 3 stroke widths (`S`/`M`/`L`), fill toggle, dark/light theme toggle, undo/redo (`Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y`). Style changes apply to the selected element too.
- **Local-first persistence & export:**
  - Save (`Ctrl+S`) and load (`Ctrl+O`) versioned JSON with atomic writes.
  - Default path: `$XDG_DATA_HOME/gpui-canvas/scene.json` (override by passing a path argument).
  - Export standalone SVG (`Ctrl+E` or **SVG** button) next to the scene JSON file.

## Run

```bash
cargo run
```

Open or create a specific diagram file:

```bash
cargo run -- path/to/diagram.json
```

## Tests

```bash
cargo test
```

## Architecture

- `src/geometry.rs` — `Vec2`, `Rect`, `Viewport` (`screen_to_world` / `world_to_screen` / `zoom_at`), geometry helpers.
- `src/scene.rs` — `Scene`, `Element`, `ElementKind`, `Style`, `Tool`, `History` (undo/redo).
- `src/hit_test.rs` — Hit testing for rects, ellipses, freehand paths, arrows/lines, and text labels.
- `src/io.rs` — Atomic JSON save/load and standalone SVG export.
- `src/render.rs` — GPUI `canvas()` painting (dot grid, shapes, arrows, text, inline caret, selection box).
- `src/ui.rs` — Floating toolbar, style bar, actions pill, zoom/status pill, and toast banner.
- `src/app.rs` — `CanvasApp` state and mouse/scroll/keyboard event handling.
