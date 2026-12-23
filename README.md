# gpui-canvas

A local-first infinite canvas whiteboard, diagramming, and presentation tool built with Rust and [GPUI](https://gpui.rs) (`gpui` 0.3 / `gpui_platform` 0.3), inspired by **Excalidraw** and **tldraw**.

**Try it in the browser:** https://abhijnanvegi.github.io/gpui-canvas/ · **Linux builds:** [Releases](https://github.com/AbhijnanVegi/gpui-canvas/releases)

## Features

- **Infinite canvas:** Pan with the **Hand** tool (`H`), `Space`+drag, middle-drag, or scroll/trackpad; zoom centered on cursor with `Ctrl+scroll` or `+` / `-` / `0`. Adaptive dot grid (`Ctrl+'` to toggle, persisted). `Shift+1` zoom to fit, `Shift+2` zoom to selection.
- **Full Excalidraw-style toolbar (with vector icons + tool lock `Q`/`L`):**
  - `H` — **Hand** (pan with plain left-drag)
  - `V` / `1` — **Select / Move**: marquee multi-select, `Shift+Click`, `Ctrl+A`, hover outlines, **8 resize handles** & arrow endpoints, smart **alignment snap guides** (hold `Shift` to disable), arrow-key nudging (`Shift` for 10px), `Delete`/`Backspace` delete.
  - `R` / `2` — **Rectangle** (adaptive rounded corners, sharp/round toggle, `Shift` for square)
  - `D` / `3` — **Diamond** (flowchart decision node, `Shift` for square)
  - `E` / `4` — **Ellipse** (smooth Catmull-Rom Bézier in Sketch mode, `Shift` for circle)
  - `A` / `5` — **Arrow / Line** (bidirectional start/end arrowhead toggles, `Shift` snaps 45°)
  - `P` / `6` — **Freehand pen** (smoothed quadratic polyline)
  - `T` / `7` — **Text label** (bundled **Excalifont**, plus `Sans` & `Mono`; `S`/`M`/`L`/`XL` sizes; double-click inside shapes to drop centered labels)
  - `F` / `8` — **Slide Frame** (click for 16:9 `960×540` slide or drag; double-click to rename)
  - `X` / `9` — **Eraser** (swipe across unlocked objects to delete on release in one undo step)
- **Inspector properties:**
  - 6 Excalidraw stroke colors, **Fill style** (None / Hachure / Cross-hatch / Solid), **Stroke width** (Thin / Bold / Heavy), **Stroke style** (Solid / Dashed / Dotted), **Sloppiness** (Clean / Sketch), **Edges** (Sharp / Round), **Opacity** (`25`/`50`/`75`/`100%`), **Font family & size**, **Arrowheads** (Start / End).
- **Groups, locking, alignment & layers:**
  - `Ctrl+G` / `Ctrl+Shift+G` group & ungroup (remapped cleanly on paste/duplicate).
  - `Ctrl+Shift+L` lock / unlock elements so they can't be moved, resized, deleted, or erased.
  - Align Left / Center / Right / Top / Middle / Bottom when ≥2 elements are selected.
  - `[` / `]` send to back / bring to front.
- **Clipboard, persistence & export:**
  - `Ctrl+C` / `Ctrl+X` / `Ctrl+V` / `Ctrl+D` (OS clipboard JSON envelope + plain text paste + in-memory fallback).
  - `Ctrl+Shift+C` **Copy as SVG** directly to the OS clipboard.
  - `Ctrl+Shift+E` **Export PDF** (multi-page vector PDF of all slide frames using bundled Excalifont, rough strokes, and hachure fills; also available in the menu and Presentation HUD).
  - Hamburger menu lists previous diagrams (`.gcanvas` and legacy `.json`) from `$XDG_DATA_HOME/gpui-canvas/` (New, Open, Delete, Save, Export SVG, Export PDF, Copy as SVG, Present, Grid toggle, Clear).
  - Persistent dark/light theme and grid preference in `settings.json`.
- **Presentation Mode (`Ctrl+Shift+P` or Play button):**
  - Full-bleed view hiding editing chrome, dot grid, and frame outlines.
  - Smooth animated ease-out camera transitions between slides, minimal bottom-center HUD, `←`/`→`/`Space`/`Enter`/`1`–`9`/`Esc` controls.
- **Keyboard shortcuts modal (`?` or bottom-right `?` button).**

## Run

```bash
cargo run
# or open/create a specific diagram file:
cargo run -- path/to/diagram.gcanvas
# or export a presentation directly to PDF:
cargo run -- --export-pdf path/to/deck.gcanvas path/to/deck.pdf [--dark|--light]
```

## Web App (WebAssembly)

Requires the `wasm32-unknown-unknown` target and `wasm-bindgen` CLI matching `Cargo.lock`:

```bash
rustup target add wasm32-unknown-unknown
./scripts/build-web.sh
python3 -m http.server 8080 -d web
```

The web build uses `gpui_platform_web` (WebGPU with WebGL2 fallback), persists diagrams and settings in `localStorage`, supports importing/downloading `.gcanvas` and `.svg` files, and prints vector slides to PDF via the browser print dialog.

## Tests

```bash
cargo test
```

## Architecture

- `src/geometry.rs` — `Vec2`, `Rect` (including adaptive `corner_radius`), `Viewport` (`screen_to_world`, `world_to_screen`, `zoom_at`, `fit_rect`, `lerp`).
- `src/scene.rs` — `Scene`, `Element`, `ElementKind`, `Style`, `StrokeStyle`, `FillStyle`, `FontFamily`, `Tool`, `History`, grouping, alignment, and slide helpers.
- `src/hit_test.rs` — Shape hit testing (rect, diamond, ellipse, freehand, arrow, text, frame), resize handles, marquee selection, and smart snap guides.
- `src/io.rs` — Atomic JSON save/load, diagram library listing, persistent `AppSettings`, clipboard envelope, and full-fidelity SVG export / copy-as-SVG.
- `src/icons.rs` — Pure GPUI vector icon set (zero external image assets).
- `src/render.rs` — GPUI `canvas()` painting (adaptive dot grid, clean & sketch shapes, hachure/cross-hatch/solid fills, dash/dot strokes, opacity, Catmull-Rom ellipses, rounded rects, diamonds, bidirectional arrows, Excalifont text, frames, snap guides, eraser trail).
- `src/ui.rs` — Floating Excalidraw/tldraw chrome (menu popover, icon toolbar, contextual inspector, paired bottom-left controls, presentation HUD, shortcuts modal).
- `src/app.rs` — `CanvasApp` state, input handling, animated camera, clipboard, and tools.
- `assets/fonts/Excalifont-Regular.ttf` — Official Excalidraw Excalifont (SIL OFL 1.1).
