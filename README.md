# gpui-canvas

A local-first infinite canvas whiteboard and diagram tool built with Rust and [GPUI](https://gpui.rs) (`gpui` 0.3 / `gpui_platform` 0.3), styled after Excalidraw and tldraw.

## Features

- **Infinite canvas:** Pan with middle-drag, `Space` + left-drag, or scroll/trackpad; zoom centered on cursor with `Ctrl+scroll` or `+` / `-` / `0`. Adaptive dot grid with subtle origin crosshair.
- **Tools (floating toolbar with vector icons + keyboard shortcuts):**
  - `V` / `1` — **Select / Move**: click or drag a **marquee box** to multi-select, `Shift+Click` to toggle, `Ctrl+A` to select all, hover outlines, **8 resize handles** (and arrow endpoint handles; hold `Shift` to keep aspect ratio or snap 45°), arrow keys nudge (`Shift` for 10px), `Delete`/`Backspace` to delete, double-click text to edit or empty canvas to add text.
  - `R` / `2` — **Rectangle** (hold `Shift` for square)
  - `E` / `3` — **Ellipse** (hold `Shift` for circle)
  - `P` / `4` — **Freehand pen** (smoothed quadratic polyline)
  - `A` / `5` — **Arrow / Line** (hold `Shift` to snap to 45°, toggle arrowhead in style bar)
  - `T` / `6` — **Text label** (click anywhere to place and type inline; `Enter` adds a newline, `Ctrl+Enter` / `Esc` / click away commits)
  - `Q` / `L` — **Tool lock** (off by default: placing a shape returns to Select like Excalidraw; lock on to keep drawing repeatedly)
- **Copy / Cut / Paste / Duplicate:**
  - `Ctrl+C` copies selected element(s) as structured JSON to the OS clipboard (with in-memory fallback).
  - `Ctrl+X` cuts selected element(s).
  - `Ctrl+V` pastes canvas elements with cascading offset — or pastes plain text from any app as a new Text label at the cursor! Also works inside inline text editing.
  - `Ctrl+D` duplicates selected element(s) in place with offset.
- **Styling, layering & history:**
  - 6 stroke colors, 3 stroke widths (`S`/`M`/`L`), Fill toggle, **Clean / Sketch** hand-drawn wobble toggle, dark/light theme toggle (`#fcfcfd` paper light mode).
  - `]` / `[` bring to front / send to back, contextual selection action pill, undo/redo (`Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y`).
- **Local-first persistence & export:**
  - Save (`Ctrl+S`) and load (`Ctrl+O`) versioned JSON with atomic writes.
  - Default path: `$XDG_DATA_HOME/gpui-canvas/scene.json` (override by passing a path argument).
  - Export standalone SVG (`Ctrl+E` or **SVG** button) next to the scene JSON file.

## Run

```bash
cargo run
# or open/create a specific diagram file:
cargo run -- path/to/diagram.json
```

## Tests

```bash
cargo test
```

## Architecture

- `src/geometry.rs` — `Vec2`, `Rect`, `Viewport` (`screen_to_world` / `world_to_screen` / `zoom_at`), geometry helpers.
- `src/scene.rs` — `Scene`, `Element`, `ElementKind`, `Style`, `Tool`, `History` (undo/redo), scaling & z-order helpers.
- `src/hit_test.rs` — Shape hit testing, handle positions & resizing, and marquee selection.
- `src/io.rs` — Atomic JSON save/load, clipboard envelope serialization, and standalone SVG export.
- `src/render.rs` — GPUI `canvas()` painting (dot grid, clean & sketch shapes, arrows, text, hover outline, selection handles, marquee box).
- `src/ui.rs` — Floating toolbar with vector icons, tool lock, contextual selection pill, style bar, actions pill, zoom/status pill, and toast banner.
- `src/app.rs` — `CanvasApp` state and mouse/scroll/keyboard/clipboard handling.
