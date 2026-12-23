use serde::{Deserialize, Serialize};

use crate::geometry::{Rect, Vec2, Viewport};

pub const SCENE_VERSION: u32 = 1;
pub const MAX_HISTORY: usize = 100;
pub const TEXT_FONT_SIZE: f32 = 20.0;
pub const TEXT_LINE_HEIGHT: f32 = 26.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Hand,
    Select,
    Rect,
    Diamond,
    Ellipse,
    Arrow,
    Freehand,
    Text,
    Frame,
    Eraser,
}

impl Tool {
    pub const ALL: [Tool; 10] = [
        Tool::Hand,
        Tool::Select,
        Tool::Rect,
        Tool::Diamond,
        Tool::Ellipse,
        Tool::Arrow,
        Tool::Freehand,
        Tool::Text,
        Tool::Frame,
        Tool::Eraser,
    ];

    pub fn badge(self) -> &'static str {
        match self {
            Tool::Hand => "H",
            Tool::Select => "1",
            Tool::Rect => "2",
            Tool::Diamond => "3",
            Tool::Ellipse => "4",
            Tool::Arrow => "5",
            Tool::Freehand => "6",
            Tool::Text => "7",
            Tool::Frame => "8",
            Tool::Eraser => "9",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

impl StrokeStyle {
    pub const ALL: [StrokeStyle; 3] = [
        StrokeStyle::Solid,
        StrokeStyle::Dashed,
        StrokeStyle::Dotted,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillStyle {
    #[default]
    Hachure,
    Solid,
    CrossHatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlignOp {
    #[default]
    Left,
    CenterX,
    Right,
    Top,
    CenterY,
    Bottom,
}

pub const FONT_SIZES: [(f32, &str); 4] = [
    (16.0, "S"),
    (20.0, "M"),
    (28.0, "L"),
    (36.0, "XL"),
];

pub const OPACITY_PRESETS: [f32; 4] = [0.25, 0.5, 0.75, 1.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontFamily {
    #[default]
    Hand,
    Sans,
    Mono,
}

impl FontFamily {
    pub const ALL: [FontFamily; 3] = [FontFamily::Hand, FontFamily::Sans, FontFamily::Mono];

    pub fn gpui_name(self) -> &'static str {
        match self {
            FontFamily::Hand => "Excalifont",
            #[cfg(not(target_family = "wasm"))]
            FontFamily::Sans => "sans-serif",
            #[cfg(target_family = "wasm")]
            FontFamily::Sans => "DejaVu Sans",
            #[cfg(not(target_family = "wasm"))]
            FontFamily::Mono => "monospace",
            #[cfg(target_family = "wasm")]
            FontFamily::Mono => "DejaVu Sans Mono",
        }
    }

    pub fn svg_family(self) -> &'static str {
        match self {
            FontFamily::Hand => "Excalifont, Virgil, cursive, sans-serif",
            FontFamily::Sans => "sans-serif",
            FontFamily::Mono => "monospace",
        }
    }

    pub fn sample(self) -> &'static str {
        match self {
            FontFamily::Hand => "Aa",
            FontFamily::Sans => "Aa",
            FontFamily::Mono => "</>",
        }
    }
}

/// Curated high-contrast stroke palette (ARGB-less `0xRRGGBB` hex integers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swatch {
    pub name: &'static str,
    pub rgb: u32,
}

pub const PALETTE: [Swatch; 6] = [
    Swatch { name: "Ink", rgb: 0x1E1E1E },
    Swatch { name: "Red", rgb: 0xE03131 },
    Swatch { name: "Green", rgb: 0x2F9E44 },
    Swatch { name: "Blue", rgb: 0x1971C2 },
    Swatch { name: "Amber", rgb: 0xF08C00 },
    Swatch { name: "Violet", rgb: 0x6741D9 },
];

pub const STROKE_WIDTHS: [(f32, &str); 3] = [(1.75, "Thin"), (3.0, "Bold"), (5.0, "Heavy")];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Style {
    /// Hex color string like `#1e1e1e`.
    pub stroke_color: String,
    pub stroke_width: f32,
    /// When true, closed shapes (Rect/Diamond/Ellipse) get a fill using `fill_style`.
    pub filled: bool,
    /// Excalidraw-inspired fill pattern when `filled` is true.
    #[serde(default)]
    pub fill_style: FillStyle,
    /// Solid, dashed, or dotted stroke style.
    #[serde(default)]
    pub stroke_style: StrokeStyle,
    /// Excalidraw-inspired deterministic hand-drawn wobble for shapes and arrows.
    #[serde(default)]
    pub rough: bool,
    /// Rounded corners for rectangles and diamonds.
    #[serde(default = "default_true")]
    pub rounded: bool,
    /// Element opacity in [0.1, 1.0].
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    /// Font family used for text labels (defaults to Excalifont).
    #[serde(default)]
    pub font_family: FontFamily,
}

fn default_opacity() -> f32 {
    1.0
}

impl Default for Style {
    fn default() -> Self {
        Self {
            stroke_color: format_hex(PALETTE[0].rgb),
            stroke_width: STROKE_WIDTHS[0].0,
            filled: false,
            fill_style: FillStyle::Hachure,
            stroke_style: StrokeStyle::Solid,
            rough: true,
            rounded: true,
            opacity: 1.0,
            font_family: FontFamily::Hand,
        }
    }
}

pub fn format_hex(rgb: u32) -> String {
    format!("#{:06x}", rgb & 0xFFFFFF)
}

pub fn parse_hex_rgb(hex: &str) -> u32 {
    let s = hex.trim().trim_start_matches('#');
    u32::from_str_radix(s, 16).unwrap_or(0x1E1E1E) & 0xFFFFFF
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ElementKind {
    Rect {
        rect: Rect,
    },
    Diamond {
        rect: Rect,
    },
    Ellipse {
        rect: Rect,
    },
    Freehand {
        points: Vec<Vec2>,
    },
    Arrow {
        start: Vec2,
        end: Vec2,
        #[serde(default)]
        arrow_start: bool,
        #[serde(default = "default_true")]
        arrowhead: bool,
    },
    Text {
        position: Vec2,
        content: String,
        #[serde(default = "default_font_size")]
        font_size: f32,
    },
    Frame {
        rect: Rect,
        #[serde(default)]
        title: String,
    },
}

fn default_true() -> bool {
    true
}

fn default_font_size() -> f32 {
    TEXT_FONT_SIZE
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub id: u64,
    pub kind: ElementKind,
    pub style: Style,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<u64>,
    #[serde(default)]
    pub locked: bool,
}

impl Element {
    pub fn translate(&mut self, delta: Vec2) {
        match &mut self.kind {
            ElementKind::Rect { rect }
            | ElementKind::Diamond { rect }
            | ElementKind::Ellipse { rect }
            | ElementKind::Frame { rect, .. } => {
                rect.x += delta.x;
                rect.y += delta.y;
            }
            ElementKind::Freehand { points } => {
                for p in points {
                    p.x += delta.x;
                    p.y += delta.y;
                }
            }
            ElementKind::Arrow { start, end, .. } => {
                start.x += delta.x;
                start.y += delta.y;
                end.x += delta.x;
                end.y += delta.y;
            }
            ElementKind::Text { position, .. } => {
                position.x += delta.x;
                position.y += delta.y;
            }
        }
    }

    pub fn scale_from_bounds(&mut self, original: &Element, old_bounds: Rect, new_bounds: Rect) {
        let old = old_bounds.normalized();
        let new = new_bounds.normalized();
        match (&mut self.kind, &original.kind) {
            (ElementKind::Rect { rect }, _)
            | (ElementKind::Diamond { rect }, _)
            | (ElementKind::Ellipse { rect }, _)
            | (ElementKind::Frame { rect, .. }, _) => {
                *rect = new;
            }
            (ElementKind::Freehand { points }, ElementKind::Freehand { points: orig_pts }) => {
                let sx = if old.w > 1e-3 { new.w / old.w } else { 1.0 };
                let sy = if old.h > 1e-3 { new.h / old.h } else { 1.0 };
                for (dst, src) in points.iter_mut().zip(orig_pts.iter()) {
                    dst.x = new.x + (src.x - old.x) * sx;
                    dst.y = new.y + (src.y - old.y) * sy;
                }
            }
            (
                ElementKind::Arrow { start, end, .. },
                ElementKind::Arrow {
                    start: orig_s,
                    end: orig_e,
                    ..
                },
            ) => {
                let sx = if old.w > 1e-3 { new.w / old.w } else { 1.0 };
                let sy = if old.h > 1e-3 { new.h / old.h } else { 1.0 };
                start.x = new.x + (orig_s.x - old.x) * sx;
                start.y = new.y + (orig_s.y - old.y) * sy;
                end.x = new.x + (orig_e.x - old.x) * sx;
                end.y = new.y + (orig_e.y - old.y) * sy;
            }
            (
                ElementKind::Text {
                    position,
                    font_size,
                    ..
                },
                ElementKind::Text {
                    font_size: orig_fs, ..
                },
            ) => {
                let scale = if old.h > 1e-3 { new.h / old.h } else { 1.0 };
                *position = Vec2::new(new.x, new.y);
                *font_size = (orig_fs * scale).clamp(8.0, 140.0);
            }
            _ => {}
        }
    }

    pub fn bounds(&self) -> Rect {
        match &self.kind {
            ElementKind::Rect { rect }
            | ElementKind::Diamond { rect }
            | ElementKind::Ellipse { rect }
            | ElementKind::Frame { rect, .. } => rect.normalized(),
            ElementKind::Freehand { points } => {
                let Some(first) = points.first() else {
                    return Rect::default();
                };
                let mut min_x = first.x;
                let mut min_y = first.y;
                let mut max_x = first.x;
                let mut max_y = first.y;
                for p in points.iter().skip(1) {
                    min_x = min_x.min(p.x);
                    min_y = min_y.min(p.y);
                    max_x = max_x.max(p.x);
                    max_y = max_y.max(p.y);
                }
                Rect {
                    x: min_x,
                    y: min_y,
                    w: max_x - min_x,
                    h: max_y - min_y,
                }
            }
            ElementKind::Arrow { start, end, .. } => Rect::from_points(*start, *end),
            ElementKind::Text {
                position,
                content,
                font_size,
            } => estimate_text_bounds(*position, content, *font_size),
        }
    }
}

/// Approximate world-space bounding box for a multi-line text label.
/// Used for hit-testing, selection frames, and SVG export viewBox calculations.
pub fn estimate_text_bounds(position: Vec2, content: &str, font_size: f32) -> Rect {
    let lines: Vec<&str> = content.split('\n').collect();
    let line_count = lines.len().max(1) as f32;
    let max_chars = lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let approx_char_w = font_size * 0.56;
    let line_h = font_size * (TEXT_LINE_HEIGHT / TEXT_FONT_SIZE);
    Rect {
        x: position.x,
        y: position.y,
        w: max_chars * approx_char_w + 4.0,
        h: line_count * line_h,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub version: u32,
    #[serde(default)]
    pub viewport: Viewport,
    pub elements: Vec<Element>,
    #[serde(default = "default_next_id")]
    pub next_id: u64,
}

fn default_next_id() -> u64 {
    1
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            version: SCENE_VERSION,
            viewport: Viewport::default(),
            elements: Vec::new(),
            next_id: 1,
        }
    }
}

impl Scene {
    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// Ensures `next_id` is strictly greater than any existing element or group id after loading.
    pub fn repair_next_id(&mut self) {
        let max_id = self
            .elements
            .iter()
            .flat_map(|e| std::iter::once(e.id).chain(e.group_id))
            .max()
            .unwrap_or(0);
        if self.next_id <= max_id {
            self.next_id = max_id + 1;
        }
    }

    pub fn push_element(&mut self, kind: ElementKind, style: Style) -> u64 {
        let id = self.alloc_id();
        self.elements.push(Element {
            id,
            kind,
            style,
            group_id: None,
            locked: false,
        });
        id
    }

    pub fn expand_with_groups(&self, ids: &[u64]) -> Vec<u64> {
        let mut out = ids.to_vec();
        let groups: Vec<u64> = self
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id))
            .filter_map(|e| e.group_id)
            .collect();
        if groups.is_empty() {
            return out;
        }
        for el in &self.elements {
            if el.group_id.is_some_and(|g| groups.contains(&g)) && !out.contains(&el.id) {
                out.push(el.id);
            }
        }
        out
    }

    pub fn group_elements(&mut self, ids: &[u64]) -> Option<u64> {
        if ids.len() < 2 {
            return None;
        }
        let gid = self.alloc_id();
        for el in &mut self.elements {
            if ids.contains(&el.id) {
                el.group_id = Some(gid);
            }
        }
        Some(gid)
    }

    pub fn ungroup_elements(&mut self, ids: &[u64]) -> bool {
        let mut changed = false;
        for el in &mut self.elements {
            if ids.contains(&el.id) && el.group_id.take().is_some() {
                changed = true;
            }
        }
        changed
    }

    pub fn align_elements(&mut self, ids: &[u64], op: AlignOp) -> bool {
        let targets: Vec<Rect> = self
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id) && !e.locked)
            .map(|e| e.bounds())
            .collect();
        if targets.len() < 2 {
            return false;
        }
        let union = targets[1..]
            .iter()
            .fold(targets[0], |acc, r| acc.union(*r));
        let mut changed = false;
        for el in &mut self.elements {
            if !ids.contains(&el.id) || el.locked {
                continue;
            }
            let b = el.bounds();
            let delta = match op {
                AlignOp::Left => Vec2::new(union.left() - b.left(), 0.0),
                AlignOp::CenterX => Vec2::new(union.center().x - b.center().x, 0.0),
                AlignOp::Right => Vec2::new(union.right() - b.right(), 0.0),
                AlignOp::Top => Vec2::new(0.0, union.top() - b.top()),
                AlignOp::CenterY => Vec2::new(0.0, union.center().y - b.center().y),
                AlignOp::Bottom => Vec2::new(0.0, union.bottom() - b.bottom()),
            };
            if delta.length() > 1e-3 {
                el.translate(delta);
                changed = true;
            }
        }
        changed
    }

    pub fn selection_bounds(&self, ids: &[u64]) -> Option<Rect> {
        let mut iter = self
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id))
            .map(|e| e.bounds());
        let first = iter.next()?;
        Some(iter.fold(first, |acc, r| acc.union(r)))
    }

    pub fn find(&self, id: u64) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }

    pub fn find_mut(&mut self, id: u64) -> Option<&mut Element> {
        self.elements.iter_mut().find(|e| e.id == id)
    }

    pub fn remove(&mut self, id: u64) -> Option<Element> {
        let idx = self.elements.iter().position(|e| e.id == id)?;
        Some(self.elements.remove(idx))
    }

    pub fn bring_to_front(&mut self, ids: &[u64]) -> bool {
        let mut changed = false;
        let mut moved = Vec::new();
        let mut kept = Vec::with_capacity(self.elements.len());
        for el in self.elements.drain(..) {
            if ids.contains(&el.id) {
                moved.push(el);
            } else {
                kept.push(el);
            }
        }
        if !moved.is_empty() && !kept.is_empty() {
            changed = true;
        }
        kept.extend(moved);
        self.elements = kept;
        changed
    }

    pub fn send_to_back(&mut self, ids: &[u64]) -> bool {
        let mut moved = Vec::new();
        let mut kept = Vec::with_capacity(self.elements.len());
        for el in self.elements.drain(..) {
            if ids.contains(&el.id) {
                moved.push(el);
            } else {
                kept.push(el);
            }
        }
        let changed = !moved.is_empty() && !kept.is_empty();
        moved.extend(kept);
        self.elements = moved;
        changed
    }

    pub fn content_bounds(&self) -> Option<Rect> {
        let mut iter = self.elements.iter().map(|e| {
            let stroke_pad = e.style.stroke_width * 0.5;
            let arrow_pad = match e.kind {
                ElementKind::Arrow { arrowhead: true, .. } => 14.0,
                ElementKind::Frame { .. } => 24.0,
                _ => 0.0,
            };
            e.bounds().expand(stroke_pad + arrow_pad)
        });
        let first = iter.next()?;
        Some(iter.fold(first, |acc, r| acc.union(r)))
    }

    /// Returns presentation slides (`Frame` elements) in stable creation order.
    pub fn slides(&self) -> Vec<(u64, Rect, String)> {
        let mut list: Vec<(u64, Rect, String)> = self
            .elements
            .iter()
            .filter_map(|e| {
                if let ElementKind::Frame { rect, title } = &e.kind {
                    Some((e.id, rect.normalized(), title.clone()))
                } else {
                    None
                }
            })
            .collect();
        list.sort_by_key(|(id, _, _)| *id);
        list
    }

    pub fn next_slide_title(&self) -> String {
        let count = self
            .elements
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Frame { .. }))
            .count();
        format!("Slide {}", count + 1)
    }
}

/// Snapshot-based undo/redo history for elements (viewport stays free to pan/zoom).
#[derive(Debug, Default)]
pub struct History {
    undo_stack: Vec<Vec<Element>>,
    redo_stack: Vec<Vec<Element>>,
}

impl History {
    pub fn record(&mut self, snapshot: Vec<Element>) {
        if self.undo_stack.last() == Some(&snapshot) {
            return;
        }
        self.undo_stack.push(snapshot);
        if self.undo_stack.len() > MAX_HISTORY {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, current: Vec<Element>) -> Option<Vec<Element>> {
        let prev = self.undo_stack.pop()?;
        self.redo_stack.push(current);
        Some(prev)
    }

    pub fn redo(&mut self, current: Vec<Element>) -> Option<Vec<Element>> {
        let next = self.redo_stack.pop()?;
        self.undo_stack.push(current);
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_undo_redo_and_truncate() {
        let mut h = History::default();
        let make = |n: u64| {
            (1..=n)
                .map(|id| Element {
                    id,
                    kind: ElementKind::Rect {
                        rect: Rect {
                            x: 0.0,
                            y: 0.0,
                            w: 10.0,
                            h: 10.0,
                        },
                    },
                    style: Style::default(),
                    group_id: None,
                    locked: false,
                })
                .collect::<Vec<_>>()
        };

        let s0 = make(0);
        let s1 = make(1);
        let s2 = make(2);
        let s3 = make(3);

        h.record(s0.clone());
        let after_undo = h.undo(s1.clone()).unwrap();
        assert_eq!(after_undo, s0);
        assert!(h.can_redo());

        let after_redo = h.redo(after_undo.clone()).unwrap();
        assert_eq!(after_redo, s1);

        // Recording a new branch clears redo stack.
        h.undo(s2.clone()).unwrap();
        h.record(s3);
        assert!(!h.can_redo());
        assert!(h.can_undo());
    }

    #[test]
    fn translate_and_bounds() {
        let mut el = Element {
            id: 1,
            kind: ElementKind::Arrow {
                start: Vec2::new(10.0, 20.0),
                end: Vec2::new(50.0, 60.0),
                arrow_start: false,
                arrowhead: true,
            },
            style: Style::default(),
            group_id: None,
            locked: false,
        };
        el.translate(Vec2::new(5.0, -10.0));
        let b = el.bounds();
        assert_eq!(b.x, 15.0);
        assert_eq!(b.y, 10.0);
        assert_eq!(b.w, 40.0);
        assert_eq!(b.h, 40.0);
    }

    #[test]
    fn parse_hex_roundtrip() {
        assert_eq!(format_hex(parse_hex_rgb("#e03131")), "#e03131");
        assert_eq!(parse_hex_rgb("invalid"), 0x1E1E1E);
    }

    #[test]
    fn scale_and_z_order() {
        let mut scene = Scene::default();
        let a = scene.push_element(
            ElementKind::Rect {
                rect: Rect {
                    x: 10.0,
                    y: 20.0,
                    w: 100.0,
                    h: 50.0,
                },
            },
            Style::default(),
        );
        let b = scene.push_element(
            ElementKind::Ellipse {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 20.0,
                    h: 20.0,
                },
            },
            Style::default(),
        );

        let orig = scene.find(a).unwrap().clone();
        let old_b = orig.bounds();
        let new_b = Rect {
            x: 10.0,
            y: 20.0,
            w: 200.0,
            h: 100.0,
        };
        scene
            .find_mut(a)
            .unwrap()
            .scale_from_bounds(&orig, old_b, new_b);
        assert_eq!(scene.find(a).unwrap().bounds(), new_b);

        scene.bring_to_front(&[a]);
        assert_eq!(scene.elements.last().unwrap().id, a);
        scene.send_to_back(&[a]);
        assert_eq!(scene.elements.first().unwrap().id, a);
        assert_eq!(scene.elements.last().unwrap().id, b);
    }

    #[test]
    fn slides_ordered_by_id() {
        let mut scene = Scene::default();
        assert_eq!(scene.next_slide_title(), "Slide 1");
        let s1 = scene.push_element(
            ElementKind::Frame {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 400.0,
                    h: 225.0,
                },
                title: "Intro".into(),
            },
            Style::default(),
        );
        assert_eq!(scene.next_slide_title(), "Slide 2");
        let s2 = scene.push_element(
            ElementKind::Frame {
                rect: Rect {
                    x: 500.0,
                    y: 0.0,
                    w: 400.0,
                    h: 225.0,
                },
                title: "Demo".into(),
            },
            Style::default(),
        );
        let slides = scene.slides();
        assert_eq!(slides.len(), 2);
        assert_eq!(slides[0].0, s1);
        assert_eq!(slides[0].2, "Intro");
        assert_eq!(slides[1].0, s2);
        assert_eq!(slides[1].2, "Demo");
    }

    #[test]
    fn group_and_align_elements() {
        let mut scene = Scene::default();
        let a = scene.push_element(
            ElementKind::Rect {
                rect: Rect {
                    x: 10.0,
                    y: 0.0,
                    w: 50.0,
                    h: 50.0,
                },
            },
            Style::default(),
        );
        let b = scene.push_element(
            ElementKind::Diamond {
                rect: Rect {
                    x: 120.0,
                    y: 80.0,
                    w: 60.0,
                    h: 60.0,
                },
            },
            Style::default(),
        );
        let gid = scene.group_elements(&[a, b]).expect("group");
        assert_eq!(scene.expand_with_groups(&[a]).len(), 2);
        assert_eq!(scene.find(b).unwrap().group_id, Some(gid));

        assert!(scene.align_elements(&[a, b], AlignOp::Left));
        assert_eq!(scene.find(b).unwrap().bounds().left(), 10.0);

        assert!(scene.ungroup_elements(&[a, b]));
        assert_eq!(scene.expand_with_groups(&[a]), vec![a]);
    }
}
