---
name: "gpui-canvas"
description: "Create, edit, validate, and open Excalidraw-style diagram JSON files and multi-slide presentations for gpui-canvas (native Rust/GPUI whiteboard). Use when the user asks to generate a diagram, flowchart, architecture sketch, whiteboard, or slide deck/presentation for gpui-canvas."
---

# gpui-canvas Diagram & Presentation Skill

Generate clean, valid, visually balanced `.gcanvas` scene files (JSON format; legacy `.json` also opens) and multi-slide presentations that open directly in **gpui-canvas** (and appear automatically in its hamburger menu library).

## File Locations & Launching

- **Library directory:** `~/.local/share/gpui-canvas/` (or `$XDG_DATA_HOME/gpui-canvas/`).
  - Save reusable diagrams here as `<slug>.gcanvas` (lowercase, hyphenated). They immediately appear under the app's **Previous diagrams** menu.
  - To avoid overwriting existing user work, check existing files first or pick a fresh descriptive filename.
- **Launch / open a diagram:**
  ```bash
  gpui-canvas /path/to/diagram.gcanvas
  ```
  (Installed at `~/.local/bin/gpui-canvas`, or run `cargo run -- /path/to/diagram.gcanvas` inside `/home/vegi/orca/projects/gpui-canvas`.)
- **Live hot-reload:** `gpui-canvas` automatically watches the open `.gcanvas` file every 350ms and reloads external changes cleanly (preserving the user's pan/zoom, active presentation slide, and pushing the prior version to Undo). Write atomically (`tmp` + `rename`) when iterating on a diagram that is already open — no restart needed!
- **Presentation mode:** Inside the app, press **`Ctrl+Shift+P`** (or click the Play button in the top-right pill). Navigate slides with `→` / `←` / `Space` / `1`–`9`, exit with `Esc`. Export slides to PDF with **`Ctrl+Shift+E`** (or `gpui-canvas --export-pdf /path/to/deck.gcanvas`).

## Scene JSON Schema (`version: 1`)

```json
{
  "version": 1,
  "viewport": {
    "offset": { "x": 0.0, "y": 0.0 },
    "zoom": 1.0
  },
  "elements": [],
  "next_id": 1
}
```

Every element in `elements`:

```json
{
  "id": 1,
  "kind": { ... },
  "style": {
    "stroke_color": "#1e1e1e",
    "stroke_width": 1.75,
    "filled": false,
    "fill_style": "hachure",
    "stroke_style": "solid",
    "rough": true,
    "rounded": true,
    "opacity": 1.0,
    "font_family": "hand"
  },
  "group_id": null,
  "locked": false
}
```

- `id`: unique positive integer (`u64`). Always set `"next_id"` to `max(all id and group_id values) + 1`.
- `group_id`: optional `u64` (omit or `null` if ungrouped). Elements sharing a `group_id` select and drag together.
- `locked`: optional `bool` (default `false`).

### Element Kinds (`kind.type`)

| `type` | Fields | Notes |
| --- | --- | --- |
| `"rect"` | `"rect": { "x", "y", "w", "h" }` | Adaptive rounded corners when `rounded: true` |
| `"diamond"` | `"rect": { "x", "y", "w", "h" }` | Flowchart decision node |
| `"ellipse"` | `"rect": { "x", "y", "w", "h" }` | Smooth Catmull-Rom Bézier in sketch mode |
| `"freehand"` | `"points": [{ "x", "y" }, ...]` | Smoothed quadratic polyline |
| `"arrow"` | `"start": { "x", "y" }`, `"end": { "x", "y" }`, `"arrow_start": bool`, `"arrowhead": bool` | Line when both arrow booleans are `false`; double-headed when both are `true` |
| `"text"` | `"position": { "x", "y" }`, `"content": "..."`, `"font_size": 20.0` | Multi-line via `\n`. Top-left anchored |
| `"frame"` | `"rect": { "x", "y", "w", "h" }`, `"title": "Slide 1"` | Presentation slide. **Slides play in ascending `id` order** |

### Style Options

- **Curated Excalidraw palette (`stroke_color`):**
  - Ink: `"#1e1e1e"` (auto-adapts to off-white in dark mode!)
  - Red: `"#e03131"`
  - Green: `"#2f9e44"`
  - Blue: `"#1971c2"`
  - Amber: `"#f08c00"`
  - Violet: `"#6741d9"`
- **`stroke_width`:** `1.75` (Thin), `3.0` (Bold), `5.0` (Heavy)
- **`filled`:** `true` / `false` (for `rect`, `diamond`, `ellipse`)
- **`fill_style`:** `"hachure"` (default Excalidraw diagonal sketch), `"cross_hatch"`, `"solid"`
- **`stroke_style`:** `"solid"`, `"dashed"`, `"dotted"`
- **`rough`:** `true` (hand-drawn Excalidraw wobble) / `false` (crisp tldraw geometry)
- **`rounded`:** `true` / `false` (rect/diamond corners)
- **`opacity`:** `0.1` to `1.0`
- **`font_family`:** `"hand"` (bundled **Excalifont** — default!), `"sans"`, `"mono"`
- **`font_size`:** `16.0` (S), `20.0` (M), `28.0` (L), `36.0` (XL)

## Layout & Typography Guidelines

Make diagrams look hand-crafted, airy, and readable:

1. **Text centering math (top-left anchored):**
   - Approximate width per char: `font_size * 0.56`
   - Line height: `font_size * 1.3`
   - To center text inside box `{ x, y, w, h }`:
     ```text
     text_x = x + (w - longest_line_chars * font_size * 0.56) / 2
     text_y = y + (h - line_count * font_size * 1.3) / 2
     ```
   - Give boxes generous padding (at least `24px` horizontal, `16px` vertical) so labels never touch borders.
2. **Arrow routing:**
   - Connect edges cleanly (right-mid → left-mid, bottom-mid → top-mid) with a `4–6px` gap so arrowheads don't poke inside shapes.
   - Avoid crossing unrelated boxes; prefer clear left-to-right or top-to-bottom flows with `60–100px` gaps between nodes.
   - Use `dashed` arrows for optional/async/feedback edges and `solid` for primary flow.
3. **Color hierarchy:**
   - Use `#1e1e1e` for default text/structure, and 1–3 accent colors with `filled: true, fill_style: "hachure"` to highlight key nodes, decisions (`#f08c00`), success/outputs (`#2f9e44`), or errors/warnings (`#e03131`).
4. **Viewport framing:**
   - For single diagrams, center the viewport on the content bounds using a comfortable zoom (`0.8–1.0`):
     `offset.x = 640 - content_center_x * zoom`, `offset.y = 400 - content_center_y * zoom`.
5. **Presentations (multi-slide decks):**
   - Use standard **16:9 frames**: `w: 960.0, h: 540.0`.
   - Lay slides out side by side with `120px` gaps: `x = i * 1080.0, y = 0.0`.
   - Assign **strictly ascending `id`s** in the exact presentation order (e.g., create each slide's `frame` element in order, or create all `frame`s with `id: 1, 2, 3, ...` first — frames always render behind content automatically!).
   - Keep **one clear idea per slide**: title at `y + 38` (`font_size: 32–36`), content cleanly inside margins (`48px` left/right, `40px` bottom), short concise labels (3–7 words per node).
   - Add a **Slide 1 cover**, **content/diagram slides**, and a clean **summary/next-steps slide** when creating full presentations.
   - Set initial `viewport` to frame Slide 1 cleanly inside `1280×800` (e.g., `offset: { x: 160, y: 130 }, zoom: 1.0`).

## Validation

Always validate generated JSON before finishing:

```bash
python3 /home/vegi/orca/projects/gpui-canvas/skill/validate_scene.py /path/to/diagram.gcanvas
```

If validation reports any errors (missing fields, duplicate IDs, bad `next_id`, invalid colors/enums, out-of-range opacity, text overflowing frames), fix them and re-run until it prints `OK`.

## Workflow

1. **Choose the output path:** `~/.local/share/gpui-canvas/<slug>.gcanvas` unless the user specifies another path.
2. **Write a small Python script** (in scratch or `/tmp`) to compute exact coordinates, box sizes, centered text positions, and arrow endpoints — avoid hand-calculating large layouts.
3. **Validate** with `skill/validate_scene.py`.
4. **Report** the saved path, slide/element summary, and offer the launch command (or launch it directly if asked).
