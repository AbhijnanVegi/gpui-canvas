use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::geometry::Vec2;
use crate::scene::{
    Element, ElementKind, FillStyle, SCENE_VERSION, Scene, StrokeStyle, TEXT_FONT_SIZE,
    TEXT_LINE_HEIGHT,
};

pub const CLIPBOARD_KIND: &str = "gpui-canvas/elements";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct ClipboardEnvelope {
    kind: String,
    version: u32,
    elements: Vec<Element>,
}

pub fn serialize_clipboard_elements(elements: &[Element]) -> Result<String> {
    let env = ClipboardEnvelope {
        kind: CLIPBOARD_KIND.to_string(),
        version: SCENE_VERSION,
        elements: elements.to_vec(),
    };
    serde_json::to_string(&env).context("failed to serialize clipboard elements")
}

pub fn parse_clipboard_elements(raw: &str) -> Option<Vec<Element>> {
    let trimmed = raw.trim();
    if !trimmed.starts_with('{') {
        return None;
    }
    let env: ClipboardEnvelope = serde_json::from_str(trimmed).ok()?;
    if env.kind != CLIPBOARD_KIND || env.elements.is_empty() {
        return None;
    }
    Some(env.elements)
}

pub fn diagrams_dir() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("gpui-canvas")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    pub modified: SystemTime,
    pub len: u64,
}

pub fn file_stamp(path: &Path) -> Option<FileStamp> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    Some(FileStamp {
        modified: meta.modified().ok()?,
        len: meta.len(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub dark_mode: bool,
    #[serde(default = "default_show_grid")]
    pub show_grid: bool,
    #[serde(default = "default_true")]
    pub auto_reload: bool,
}

fn default_show_grid() -> bool {
    true
}

fn default_true() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            dark_mode: false,
            show_grid: true,
            auto_reload: true,
        }
    }
}

pub fn settings_path() -> PathBuf {
    diagrams_dir().join("settings.json")
}

pub fn load_settings() -> AppSettings {
    let path = settings_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppSettings::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_settings(settings: &AppSettings) -> Result<()> {
    let path = settings_path();
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory {}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(settings).context("failed to serialize settings")?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json)
        .with_context(|| format!("failed to write temp file {}", tmp_path.display()))?;
    fs::rename(&tmp_path, &path)
        .with_context(|| format!("failed to move temp file into {}", path.display()))?;
    Ok(())
}

pub fn default_scene_path() -> PathBuf {
    diagrams_dir().join("scene.json")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedDiagram {
    pub path: PathBuf,
    pub name: String,
    pub element_count: usize,
    pub modified_secs: u64,
}

/// Lists valid saved diagram JSON files in `dir`, newest first.
pub fn list_saved_diagrams(dir: &Path) -> Vec<SavedDiagram> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if path.file_name().and_then(|n| n.to_str()) == Some("settings.json") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Ok(scene) = load_scene(&path) else {
            continue;
        };
        let modified_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("diagram")
            .to_string();
        out.push(SavedDiagram {
            path,
            name,
            element_count: scene.elements.len(),
            modified_secs,
        });
    }
    out.sort_by(|a, b| {
        b.modified_secs
            .cmp(&a.modified_secs)
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

/// Returns a fresh unused diagram filename (`diagram-1.json`, `diagram-2.json`, ...) in `dir`.
pub fn new_diagram_path(dir: &Path) -> PathBuf {
    for n in 1..10_000 {
        let candidate = dir.join(format!("diagram-{n}.json"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join("diagram-new.json")
}

pub fn default_svg_path(scene_path: &Path) -> PathBuf {
    scene_path.with_extension("svg")
}

pub fn save_scene(scene: &Scene, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory {}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(scene).context("failed to serialize scene")?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json)
        .with_context(|| format!("failed to write temp file {}", tmp_path.display()))?;
    fs::rename(&tmp_path, path)
        .with_context(|| format!("failed to move temp file into {}", path.display()))?;
    Ok(())
}

pub fn load_scene(path: &Path) -> Result<Scene> {
    let raw =
        fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display()))?;
    let mut scene: Scene =
        serde_json::from_str(&raw).with_context(|| format!("invalid scene JSON in {}", path.display()))?;
    scene.repair_next_id();
    Ok(scene)
}

pub fn export_svg_to_file(scene: &Scene, path: &Path, bg_hex: &str) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory {}", parent.display()))?;
    }
    let svg = export_svg(scene, bg_hex);
    fs::write(path, svg).with_context(|| format!("failed to write SVG {}", path.display()))?;
    Ok(())
}

pub fn export_elements_svg(elements: &[Element], bg_hex: Option<&str>) -> String {
    let mut temp = Scene::default();
    temp.elements = elements.to_vec();
    export_svg_inner(&temp, bg_hex)
}

pub fn export_svg(scene: &Scene, bg_hex: &str) -> String {
    export_svg_inner(scene, Some(bg_hex))
}

fn export_svg_inner(scene: &Scene, bg_hex: Option<&str>) -> String {
    let padding = 40.0;
    let view_box = match scene.content_bounds() {
        Some(b) => b.expand(padding),
        None => crate::geometry::Rect {
            x: 0.0,
            y: 0.0,
            w: 640.0,
            h: 400.0,
        },
    };
    let w = view_box.w.max(1.0);
    let h = view_box.h.max(1.0);

    let mut out = String::new();
    out.push_str(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.1}" height="{h:.1}" viewBox="{x:.1} {y:.1} {w:.1} {h:.1}">"#,
        x = view_box.x,
        y = view_box.y,
        w = w,
        h = h,
    ));
    out.push('\n');
    if let Some(bg) = bg_hex {
        out.push_str(&format!(
            r#"  <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" fill="{bg}"/>"#,
            x = view_box.x,
            y = view_box.y,
            w = w,
            h = h,
        ));
        out.push('\n');
    }

    for el in &scene.elements {
        write_element_svg(&mut out, el);
    }

    out.push_str("</svg>\n");
    out
}

fn svg_dash_attr(style: StrokeStyle, sw: f32) -> String {
    match style {
        StrokeStyle::Solid => String::new(),
        StrokeStyle::Dashed => format!(r#" stroke-dasharray="{:.1} {:.1}""#, sw * 4.0, sw * 2.5),
        StrokeStyle::Dotted => format!(r#" stroke-dasharray="{:.1} {:.1}""#, sw * 0.6, sw * 2.2),
    }
}

fn write_element_svg(out: &mut String, el: &Element) {
    let stroke = &el.style.stroke_color;
    let sw = el.style.stroke_width;
    let opacity = el.style.opacity.clamp(0.1, 1.0);
    let op_attr = if opacity < 0.999 {
        format!(r#" opacity="{opacity:.2}""#)
    } else {
        String::new()
    };
    let dash_attr = svg_dash_attr(el.style.stroke_style, sw);
    let fill = if el.style.filled {
        stroke.as_str()
    } else {
        "none"
    };
    let fill_opacity = if el.style.filled {
        match el.style.fill_style {
            FillStyle::Solid => r#" fill-opacity="0.32""#,
            FillStyle::Hachure | FillStyle::CrossHatch => r#" fill-opacity="0.2""#,
        }
    } else {
        ""
    };

    match &el.kind {
        ElementKind::Rect { rect } => {
            let r = rect.normalized();
            let rad = if el.style.rounded {
                r.corner_radius()
            } else {
                0.0
            };
            out.push_str(&format!(
                r#"  <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rad:.1}" ry="{rad:.1}" fill="{fill}"{fill_opacity} stroke="{stroke}" stroke-width="{sw:.1}"{dash_attr}{op_attr}/>"#,
                r.x, r.y, r.w, r.h,
            ));
            out.push('\n');
        }
        ElementKind::Diamond { rect } => {
            let r = rect.normalized();
            let cx = r.x + r.w * 0.5;
            let cy = r.y + r.h * 0.5;
            out.push_str(&format!(
                r#"  <polygon points="{cx:.1},{:.1} {:.1},{cy:.1} {cx:.1},{:.1} {:.1},{cy:.1}" fill="{fill}"{fill_opacity} stroke="{stroke}" stroke-width="{sw:.1}" stroke-linejoin="round"{dash_attr}{op_attr}/>"#,
                r.top(),
                r.right(),
                r.bottom(),
                r.left(),
            ));
            out.push('\n');
        }
        ElementKind::Ellipse { rect } => {
            let r = rect.normalized();
            let cx = r.x + r.w * 0.5;
            let cy = r.y + r.h * 0.5;
            let rx = r.w * 0.5;
            let ry = r.h * 0.5;
            out.push_str(&format!(
                r#"  <ellipse cx="{cx:.1}" cy="{cy:.1}" rx="{rx:.1}" ry="{ry:.1}" fill="{fill}"{fill_opacity} stroke="{stroke}" stroke-width="{sw:.1}"{dash_attr}{op_attr}/>"#,
            ));
            out.push('\n');
        }
        ElementKind::Freehand { points } => {
            if points.is_empty() {
                return;
            }
            let d = if points.len() == 1 {
                let p = points[0];
                format!("M {:.1} {:.1} L {:.1} {:.1}", p.x, p.y, p.x + 0.1, p.y)
            } else {
                let mut d = format!("M {:.1} {:.1}", points[0].x, points[0].y);
                for win in points.windows(2) {
                    let mid = Vec2::new((win[0].x + win[1].x) * 0.5, (win[0].y + win[1].y) * 0.5);
                    d.push_str(&format!(
                        " Q {:.1} {:.1} {:.1} {:.1}",
                        win[0].x, win[0].y, mid.x, mid.y
                    ));
                }
                if let Some(last) = points.last() {
                    d.push_str(&format!(" L {:.1} {:.1}", last.x, last.y));
                }
                d
            };
            out.push_str(&format!(
                r#"  <path d="{d}" fill="none" stroke="{stroke}" stroke-width="{sw:.1}" stroke-linecap="round" stroke-linejoin="round"{dash_attr}{op_attr}/>"#,
            ));
            out.push('\n');
        }
        ElementKind::Arrow {
            start,
            end,
            arrow_start,
            arrowhead,
        } => {
            out.push_str(&format!(
                r#"  <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{stroke}" stroke-width="{sw:.1}" stroke-linecap="round"{dash_attr}{op_attr}/>"#,
                start.x, start.y, end.x, end.y,
            ));
            out.push('\n');
            if *arrow_start && let Some((p1, p2)) = arrowhead_points(*end, *start, sw) {
                out.push_str(&format!(
                    r#"  <polyline points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="none" stroke="{stroke}" stroke-width="{sw:.1}" stroke-linecap="round" stroke-linejoin="round"{op_attr}/>"#,
                    p1.x, p1.y, start.x, start.y, p2.x, p2.y,
                ));
                out.push('\n');
            }
            if *arrowhead && let Some((p1, p2)) = arrowhead_points(*start, *end, sw) {
                out.push_str(&format!(
                    r#"  <polyline points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="none" stroke="{stroke}" stroke-width="{sw:.1}" stroke-linecap="round" stroke-linejoin="round"{op_attr}/>"#,
                    p1.x, p1.y, end.x, end.y, p2.x, p2.y,
                ));
                out.push('\n');
            }
        }
        ElementKind::Text {
            position,
            content,
            font_size,
        } => {
            let line_h = font_size * (TEXT_LINE_HEIGHT / TEXT_FONT_SIZE);
            let family = el.style.font_family.svg_family();
            out.push_str(&format!(
                r#"  <text x="{:.1}" y="{:.1}" fill="{stroke}" font-family="{family}" font-size="{font_size:.1}"{op_attr}>"#,
                position.x,
                position.y + *font_size,
            ));
            for (i, line) in content.split('\n').enumerate() {
                if i == 0 {
                    out.push_str(&escape_xml(line));
                } else {
                    out.push_str(&format!(
                        r#"<tspan x="{:.1}" dy="{line_h:.1}">{}</tspan>"#,
                        position.x,
                        escape_xml(line),
                    ));
                }
            }
            out.push_str("</text>\n");
        }
        ElementKind::Frame { rect, title } => {
            let r = rect.normalized();
            out.push_str(&format!(
                r#"  <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="12" ry="12" fill="none" stroke="{stroke}" stroke-opacity="0.45" stroke-width="1.5" stroke-dasharray="6 4"/>"#,
                r.x, r.y, r.w, r.h,
            ));
            out.push('\n');
            if !title.is_empty() {
                out.push_str(&format!(
                    r#"  <text x="{:.1}" y="{:.1}" fill="{stroke}" fill-opacity="0.7" font-family="sans-serif" font-size="13">{}</text>"#,
                    r.x + 2.0,
                    r.y - 8.0,
                    escape_xml(title),
                ));
                out.push('\n');
            }
        }
    }
}

/// Computes the two wing points of an open arrowhead ending at `end`.
pub fn arrowhead_points(start: Vec2, end: Vec2, stroke_width: f32) -> Option<(Vec2, Vec2)> {
    let dir = end.sub(start);
    let len = dir.length();
    if len < 4.0 {
        return None;
    }
    let head_len = (12.0 + stroke_width * 2.0).min(len * 0.45);
    let angle = dir.y.atan2(dir.x);
    let spread = 0.45_f32;
    let p1 = Vec2::new(
        end.x - head_len * (angle - spread).cos(),
        end.y - head_len * (angle - spread).sin(),
    );
    let p2 = Vec2::new(
        end.x - head_len * (angle + spread).cos(),
        end.y - head_len * (angle + spread).sin(),
    );
    Some((p1, p2))
}

fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Rect;
    use crate::scene::Style;

    #[test]
    fn json_save_and_load_roundtrip() {
        let mut scene = Scene::default();
        scene.viewport.offset = Vec2::new(12.0, -34.0);
        scene.viewport.zoom = 1.5;
        scene.push_element(
            ElementKind::Rect {
                rect: Rect {
                    x: 10.0,
                    y: 20.0,
                    w: 120.0,
                    h: 60.0,
                },
            },
            Style {
                stroke_color: "#60a5fa".into(),
                stroke_width: 3.5,
                filled: true,
                fill_style: FillStyle::Hachure,
                stroke_style: StrokeStyle::Solid,
                rough: false,
                rounded: true,
                opacity: 1.0,
                font_family: crate::scene::FontFamily::Hand,
            },
        );
        scene.push_element(
            ElementKind::Text {
                position: Vec2::new(24.0, 40.0),
                content: "Hello\n<World>".into(),
                font_size: 20.0,
            },
            Style::default(),
        );

        let dir = std::env::temp_dir().join(format!("gpui-canvas-test-{}", std::process::id()));
        let path = dir.join("nested").join("scene.json");
        save_scene(&scene, &path).expect("save");
        let loaded = load_scene(&path).expect("load");
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(loaded, scene);
    }

    #[test]
    fn svg_export_contains_shapes_and_escapes_xml() {
        let mut scene = Scene::default();
        scene.push_element(
            ElementKind::Rect {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 50.0,
                },
            },
            Style {
                stroke_color: "#34d399".into(),
                stroke_width: 2.0,
                filled: true,
                fill_style: FillStyle::Solid,
                stroke_style: StrokeStyle::Dashed,
                rough: false,
                rounded: true,
                opacity: 1.0,
                font_family: crate::scene::FontFamily::Hand,
            },
        );
        scene.push_element(
            ElementKind::Ellipse {
                rect: Rect {
                    x: 120.0,
                    y: 10.0,
                    w: 60.0,
                    h: 40.0,
                },
            },
            Style::default(),
        );
        scene.push_element(
            ElementKind::Arrow {
                start: Vec2::new(100.0, 25.0),
                end: Vec2::new(120.0, 30.0),
                arrow_start: false,
                arrowhead: true,
            },
            Style::default(),
        );
        scene.push_element(
            ElementKind::Text {
                position: Vec2::new(10.0, 10.0),
                content: "A & B <C>\nLine 2".into(),
                font_size: 20.0,
            },
            Style::default(),
        );

        let svg = export_svg(&scene, "#16171b");
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("<rect "));
        assert!(svg.contains("<ellipse "));
        assert!(svg.contains("<line "));
        assert!(svg.contains("<polyline "));
        assert!(svg.contains("A &amp; B &lt;C&gt;"));
        assert!(svg.contains("<tspan "));
        assert!(svg.contains("fill-opacity=\"0.32\""));
        assert!(svg.contains("stroke-dasharray="));
        assert!(svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn svg_export_empty_scene() {
        let svg = export_svg(&Scene::default(), "#16171b");
        assert!(svg.contains("viewBox=\"0.0 0.0 640.0 400.0\""));
    }

    #[test]
    fn clipboard_envelope_roundtrip_and_plain_text_ignored() {
        let el = Element {
            id: 42,
            kind: ElementKind::Rect {
                rect: Rect {
                    x: 5.0,
                    y: 6.0,
                    w: 70.0,
                    h: 80.0,
                },
            },
            style: Style::default(),
            group_id: None,
            locked: false,
        };
        let encoded = serialize_clipboard_elements(&[el.clone()]).expect("encode");
        assert_eq!(parse_clipboard_elements(&encoded), Some(vec![el]));
        assert_eq!(parse_clipboard_elements("just plain text"), None);
        assert_eq!(parse_clipboard_elements(r#"{"other": true}"#), None);
    }

    #[test]
    fn list_and_allocate_saved_diagrams() {
        let dir = std::env::temp_dir().join(format!("gpui-canvas-list-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let p1 = new_diagram_path(&dir);
        assert!(p1.ends_with("diagram-1.json"));

        let mut s1 = Scene::default();
        s1.push_element(
            ElementKind::Rect {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 10.0,
                    h: 10.0,
                },
            },
            Style::default(),
        );
        save_scene(&s1, &p1).expect("save s1");
        let p2 = new_diagram_path(&dir);
        assert!(p2.ends_with("diagram-2.json"));
        save_scene(&Scene::default(), &p2).expect("save s2");

        // Write an invalid json file that should be skipped cleanly.
        fs::write(dir.join("broken.json"), "not json").expect("write broken");

        let list = list_saved_diagrams(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(list.len(), 2);
        assert!(list.iter().any(|d| d.name == "diagram-1" && d.element_count == 1));
        assert!(list.iter().any(|d| d.name == "diagram-2" && d.element_count == 0));
    }

    #[test]
    fn settings_json_roundtrip() {
        let s = AppSettings {
            dark_mode: true,
            show_grid: false,
            auto_reload: true,
        };
        let encoded = serde_json::to_string(&s).expect("encode");
        let decoded: AppSettings = serde_json::from_str(&encoded).expect("decode");
        assert_eq!(decoded, s);
    }

    #[test]
    fn file_stamp_detects_writes() {
        let path = std::env::temp_dir().join(format!("gpui-canvas-stamp-{}.json", std::process::id()));
        fs::write(&path, "{}").expect("write");
        let s1 = file_stamp(&path).expect("stamp 1");
        assert_eq!(s1.len, 2);
        fs::write(&path, "{\"a\":1}").expect("rewrite");
        let s2 = file_stamp(&path).expect("stamp 2");
        let _ = fs::remove_file(&path);
        assert_ne!(s1, s2);
    }
}
