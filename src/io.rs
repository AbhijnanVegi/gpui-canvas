#[cfg(not(target_family = "wasm"))]
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(not(target_family = "wasm"))]
use std::process::Command;

#[cfg(not(target_family = "wasm"))]
use anyhow::bail;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::geometry::{Rect, Vec2};
use crate::render::{jitter, resolve_stroke_rgb};
use crate::scene::{
    Element, ElementKind, FillStyle, SCENE_VERSION, Scene, StrokeStyle, TEXT_FONT_SIZE,
    TEXT_LINE_HEIGHT, format_hex, parse_hex_rgb,
};
use crate::time::{SystemTime, UNIX_EPOCH};

#[cfg(not(target_family = "wasm"))]
const BUNDLED_EXCALIFONT: &[u8] = include_bytes!("../assets/fonts/Excalifont-Regular.ttf");

#[cfg(target_family = "wasm")]
mod web_bridge {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = gpuiCanvasPrintSlides, catch)]
        pub fn print_slides(
            svgs_json: &str,
            page_w: f32,
            page_h: f32,
            title: &str,
            bg_hex: &str,
        ) -> Result<(), JsValue>;
    }
}

#[cfg(target_family = "wasm")]
const WEB_SETTINGS_KEY: &str = "gpui-canvas:settings";
#[cfg(target_family = "wasm")]
const WEB_DIAGRAM_PREFIX: &str = "gpui-canvas:diagram:";
#[cfg(target_family = "wasm")]
const WEB_META_PREFIX: &str = "gpui-canvas:meta:";

#[cfg(target_family = "wasm")]
fn web_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

#[cfg(target_family = "wasm")]
fn web_file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("scene.gcanvas")
        .to_string()
}

#[cfg(target_family = "wasm")]
fn web_diagram_key(path: &Path) -> String {
    format!("{WEB_DIAGRAM_PREFIX}{}", web_file_name(path))
}

#[cfg(target_family = "wasm")]
fn web_meta_key(path: &Path) -> String {
    format!("{WEB_META_PREFIX}{}", web_file_name(path))
}

#[cfg(target_family = "wasm")]
fn trigger_download(filename: &str, content: &str, mime: &str) -> Result<()> {
    use wasm_bindgen::JsCast;

    let window = web_sys::window().context("no browser window")?;
    let document = window.document().context("no browser document")?;
    let body = document.body().context("no document body")?;

    let parts = js_sys::Array::new();
    parts.push(&wasm_bindgen::JsValue::from_str(content));
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &opts)
        .map_err(|e| anyhow::anyhow!("failed to create Blob: {e:?}"))?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|e| anyhow::anyhow!("failed to create object URL: {e:?}"))?;

    let anchor: web_sys::HtmlAnchorElement = document
        .create_element("a")
        .map_err(|e| anyhow::anyhow!("failed to create anchor: {e:?}"))?
        .dyn_into()
        .map_err(|_| anyhow::anyhow!("element is not an anchor"))?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    let _ = anchor.style().set_property("display", "none");
    let _ = body.append_child(&anchor);
    anchor.click();
    let _ = body.remove_child(&anchor);
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

#[cfg(target_family = "wasm")]
pub fn pick_scene_file(on_loaded: impl FnOnce(String, String) + 'static) {
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let Some(body) = document.body() else {
        return;
    };
    let Ok(el) = document.create_element("input") else {
        return;
    };
    let Ok(input) = el.dyn_into::<web_sys::HtmlInputElement>() else {
        return;
    };
    input.set_type("file");
    input.set_accept(".gcanvas,.json,application/json");
    let _ = input.style().set_property("display", "none");
    let _ = body.append_child(&input);

    let on_loaded = Rc::new(RefCell::new(Some(on_loaded)));
    let input_for_cb = input.clone();
    let body_for_cb = body.clone();

    let change_cb = Rc::new(RefCell::new(None::<Closure<dyn FnMut()>>));
    let change_cb_holder = Rc::clone(&change_cb);
    let closure = Closure::once(move || {
        let file = input_for_cb.files().and_then(|files| files.get(0));
        let _ = body_for_cb.remove_child(&input_for_cb);
        let _ = change_cb_holder.borrow_mut().take();
        let Some(file) = file else {
            return;
        };
        let filename = file.name();
        let Ok(reader) = web_sys::FileReader::new() else {
            return;
        };
        let reader_for_load = reader.clone();
        let on_loaded_inner = Rc::clone(&on_loaded);
        let onload = Closure::once(move || {
            if let Ok(result) = reader_for_load.result()
                && let Some(text) = result.as_string()
                && let Some(cb) = on_loaded_inner.borrow_mut().take()
            {
                cb(filename, text);
            }
        });
        reader.set_onload(Some(onload.as_ref().unchecked_ref()));
        onload.forget();
        let _ = reader.read_as_text(&file);
    });

    input.set_onchange(Some(closure.as_ref().unchecked_ref()));
    *change_cb.borrow_mut() = Some(closure);
    input.click();
}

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

#[cfg(not(target_family = "wasm"))]
pub fn diagrams_dir() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("gpui-canvas")
}

#[cfg(target_family = "wasm")]
pub fn diagrams_dir() -> PathBuf {
    PathBuf::from("browser")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    pub modified: SystemTime,
    pub len: u64,
}

#[cfg(not(target_family = "wasm"))]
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

#[cfg(target_family = "wasm")]
pub fn file_stamp(_path: &Path) -> Option<FileStamp> {
    None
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

#[cfg(not(target_family = "wasm"))]
pub fn settings_path() -> PathBuf {
    diagrams_dir().join("settings.json")
}

#[cfg(not(target_family = "wasm"))]
pub fn load_settings() -> AppSettings {
    let path = settings_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppSettings::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

#[cfg(target_family = "wasm")]
pub fn load_settings() -> AppSettings {
    let Some(storage) = web_storage() else {
        return AppSettings::default();
    };
    let Ok(Some(raw)) = storage.get_item(WEB_SETTINGS_KEY) else {
        return AppSettings::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

#[cfg(not(target_family = "wasm"))]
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

#[cfg(target_family = "wasm")]
pub fn save_settings(settings: &AppSettings) -> Result<()> {
    let storage = web_storage().context("localStorage is unavailable")?;
    let json = serde_json::to_string(settings).context("failed to serialize settings")?;
    storage
        .set_item(WEB_SETTINGS_KEY, &json)
        .map_err(|e| anyhow::anyhow!("failed to save settings: {e:?}"))?;
    Ok(())
}

pub const SCENE_EXT: &str = "gcanvas";

pub fn default_scene_path() -> PathBuf {
    diagrams_dir().join(format!("scene.{SCENE_EXT}"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedDiagram {
    pub path: PathBuf,
    pub name: String,
    pub element_count: usize,
    pub modified_secs: u64,
}

/// Lists valid saved diagram files (`.gcanvas` and legacy `.json`) in `dir`, newest first.
#[cfg(not(target_family = "wasm"))]
pub fn list_saved_diagrams(dir: &Path) -> Vec<SavedDiagram> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str());
        if !matches!(ext, Some(SCENE_EXT) | Some("json")) {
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

#[cfg(target_family = "wasm")]
pub fn list_saved_diagrams(dir: &Path) -> Vec<SavedDiagram> {
    let Some(storage) = web_storage() else {
        return Vec::new();
    };
    let len = storage.length().unwrap_or(0);
    let mut out = Vec::new();
    for i in 0..len {
        let Ok(Some(key)) = storage.key(i) else {
            continue;
        };
        let Some(filename) = key.strip_prefix(WEB_DIAGRAM_PREFIX) else {
            continue;
        };
        let Ok(Some(raw)) = storage.get_item(&key) else {
            continue;
        };
        let Ok(scene) = serde_json::from_str::<Scene>(&raw) else {
            continue;
        };
        let path = dir.join(filename);
        let modified_secs = storage
            .get_item(&format!("{WEB_META_PREFIX}{filename}"))
            .ok()
            .flatten()
            .and_then(|s| s.parse::<u64>().ok())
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

/// Returns a fresh unused diagram filename (`diagram-1.gcanvas`, `diagram-2.gcanvas`, ...) in `dir`.
#[cfg(not(target_family = "wasm"))]
pub fn new_diagram_path(dir: &Path) -> PathBuf {
    for n in 1..10_000 {
        let candidate = dir.join(format!("diagram-{n}.{SCENE_EXT}"));
        let legacy = dir.join(format!("diagram-{n}.json"));
        if !candidate.exists() && !legacy.exists() {
            return candidate;
        }
    }
    dir.join(format!("diagram-new.{SCENE_EXT}"))
}

#[cfg(target_family = "wasm")]
pub fn new_diagram_path(dir: &Path) -> PathBuf {
    let storage = web_storage();
    for n in 1..10_000 {
        let fname = format!("diagram-{n}.{SCENE_EXT}");
        let exists = storage
            .as_ref()
            .and_then(|s| s.get_item(&format!("{WEB_DIAGRAM_PREFIX}{fname}")).ok())
            .flatten()
            .is_some();
        if !exists {
            return dir.join(fname);
        }
    }
    dir.join(format!("diagram-new.{SCENE_EXT}"))
}

pub fn default_svg_path(scene_path: &Path) -> PathBuf {
    scene_path.with_extension("svg")
}

pub fn default_pdf_path(scene_path: &Path) -> PathBuf {
    scene_path.with_extension("pdf")
}

#[cfg(not(target_family = "wasm"))]
pub fn save_scene(scene: &Scene, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory {}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(scene).context("failed to serialize scene")?;
    let tmp_ext = match path.extension().and_then(|e| e.to_str()) {
        Some(ext) if !ext.is_empty() => format!("{ext}.tmp"),
        _ => "tmp".to_string(),
    };
    let tmp_path = path.with_extension(tmp_ext);
    fs::write(&tmp_path, json)
        .with_context(|| format!("failed to write temp file {}", tmp_path.display()))?;
    fs::rename(&tmp_path, path)
        .with_context(|| format!("failed to move temp file into {}", path.display()))?;
    Ok(())
}

#[cfg(target_family = "wasm")]
pub fn save_scene(scene: &Scene, path: &Path) -> Result<()> {
    let storage = web_storage().context("localStorage is unavailable")?;
    let json = serde_json::to_string(scene).context("failed to serialize scene")?;
    storage
        .set_item(&web_diagram_key(path), &json)
        .map_err(|e| anyhow::anyhow!("failed to save diagram (storage quota exceeded?): {e:?}"))?;
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let _ = storage.set_item(&web_meta_key(path), &now_secs.to_string());
    Ok(())
}

#[cfg(not(target_family = "wasm"))]
pub fn scene_exists(path: &Path) -> bool {
    path.exists()
}

#[cfg(target_family = "wasm")]
pub fn scene_exists(path: &Path) -> bool {
    web_storage()
        .and_then(|s| s.get_item(&web_diagram_key(path)).ok())
        .flatten()
        .is_some()
}

#[cfg(not(target_family = "wasm"))]
pub fn load_scene(path: &Path) -> Result<Scene> {
    let raw =
        fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display()))?;
    parse_scene_json(&raw, path)
}

#[cfg(target_family = "wasm")]
pub fn load_scene(path: &Path) -> Result<Scene> {
    let storage = web_storage().context("localStorage is unavailable")?;
    let raw = storage
        .get_item(&web_diagram_key(path))
        .map_err(|e| anyhow::anyhow!("failed to read diagram: {e:?}"))?
        .with_context(|| format!("no saved diagram named {}", web_file_name(path)))?;
    parse_scene_json(&raw, path)
}

pub fn parse_scene_json(raw: &str, path: &Path) -> Result<Scene> {
    let mut scene: Scene =
        serde_json::from_str(raw).with_context(|| format!("invalid scene JSON in {}", path.display()))?;
    scene.repair_next_id();
    Ok(scene)
}

#[cfg(not(target_family = "wasm"))]
pub fn delete_scene(path: &Path) -> Result<()> {
    fs::remove_file(path).with_context(|| format!("failed to delete {}", path.display()))
}

#[cfg(target_family = "wasm")]
pub fn delete_scene(path: &Path) -> Result<()> {
    let storage = web_storage().context("localStorage is unavailable")?;
    let _ = storage.remove_item(&web_diagram_key(path));
    let _ = storage.remove_item(&web_meta_key(path));
    Ok(())
}

#[cfg(target_family = "wasm")]
pub fn download_scene_file(scene: &Scene, path: &Path) -> Result<()> {
    let json = serde_json::to_string_pretty(scene).context("failed to serialize scene")?;
    let name = web_file_name(path);
    trigger_download(&name, &json, "application/json")
}

#[cfg(not(target_family = "wasm"))]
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

#[cfg(target_family = "wasm")]
pub fn export_svg_to_file(scene: &Scene, path: &Path, bg_hex: &str) -> Result<()> {
    let svg = export_svg(scene, bg_hex);
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("diagram.svg");
    trigger_download(name, &svg, "image/svg+xml;charset=utf-8")
}

pub fn export_elements_svg(elements: &[Element], bg_hex: Option<&str>) -> String {
    let mut temp = Scene::default();
    temp.elements = elements.to_vec();
    export_svg_inner(&temp, bg_hex)
}

pub fn export_svg(scene: &Scene, bg_hex: &str) -> String {
    export_svg_inner(scene, Some(bg_hex))
}

#[cfg(not(target_family = "wasm"))]
struct TempDirGuard(PathBuf);

#[cfg(not(target_family = "wasm"))]
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn pdf_pages(scene: &Scene) -> Vec<Rect> {
    let slides = scene.slides();
    if !slides.is_empty() {
        slides.into_iter().map(|(_, rect, _)| rect.normalized()).collect()
    } else {
        let padding = 40.0;
        let bounds = match scene.content_bounds() {
            Some(b) => b.expand(padding),
            None => Rect {
                x: 0.0,
                y: 0.0,
                w: 960.0,
                h: 540.0,
            },
        };
        vec![bounds]
    }
}

/// Exports presentation slides (`Frame` elements, in creation order) to a multi-page vector PDF.
/// Falls back to a single page covering the canvas content bounds when there are no frames.
/// Returns the number of exported pages.
#[cfg(not(target_family = "wasm"))]
pub fn export_pdf_to_file(scene: &Scene, path: &Path, dark: bool, bg_hex: &str) -> Result<usize> {
    let pages = pdf_pages(scene);

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory {}", parent.display()))?;
    }

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_dir = TempDirGuard(
        std::env::temp_dir().join(format!("gpui-canvas-pdf-{}-{nanos}", std::process::id())),
    );
    let fonts_dir = tmp_dir.0.join("fonts");
    fs::create_dir_all(&fonts_dir)
        .with_context(|| format!("failed to create temp dir {}", fonts_dir.display()))?;

    // Expose bundled Excalifont to Pango/fontconfig while keeping system fallbacks for Unicode math.
    fs::write(fonts_dir.join("Excalifont-Regular.ttf"), BUNDLED_EXCALIFONT)
        .context("failed to write bundled Excalifont for PDF export")?;
    let fonts_conf = tmp_dir.0.join("fonts.conf");
    let fonts_dir_xml = escape_xml(&fonts_dir.to_string_lossy());
    fs::write(
        &fonts_conf,
        format!(
            "<?xml version=\"1.0\"?>\n\
<!DOCTYPE fontconfig SYSTEM \"fonts.dtd\">\n\
<fontconfig>\n\
  <include ignore_missing=\"yes\">/etc/fonts/fonts.conf</include>\n\
  <dir>{fonts_dir_xml}</dir>\n\
</fontconfig>\n"
        ),
    )
    .context("failed to write temporary fontconfig file")?;

    let mut svg_paths = Vec::with_capacity(pages.len());
    for (idx, rect) in pages.iter().enumerate() {
        let svg_path = tmp_dir.0.join(format!("slide-{:04}.svg", idx + 1));
        let svg = export_slide_svg(scene, *rect, dark, bg_hex);
        fs::write(&svg_path, svg)
            .with_context(|| format!("failed to write slide SVG {}", svg_path.display()))?;
        svg_paths.push(svg_path);
    }

    let tmp_pdf = path.with_extension("pdf.tmp");
    let mut cmd = Command::new("rsvg-convert");
    cmd.env("FONTCONFIG_FILE", &fonts_conf)
        .arg("-f")
        .arg("pdf")
        .arg("-o")
        .arg(&tmp_pdf);
    for svg_path in &svg_paths {
        cmd.arg(svg_path);
    }

    let output = match cmd.output() {
        Ok(out) => out,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            bail!("rsvg-convert not found (install the librsvg package to export PDFs)");
        }
        Err(err) => {
            return Err(err).context("failed to invoke rsvg-convert");
        }
    };

    if !output.status.success() {
        let _ = fs::remove_file(&tmp_pdf);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim();
        if detail.is_empty() {
            bail!("rsvg-convert exited with status {}", output.status);
        }
        bail!("rsvg-convert failed: {detail}");
    }

    if let Err(err) = fs::rename(&tmp_pdf, path) {
        let _ = fs::remove_file(&tmp_pdf);
        return Err(err)
            .with_context(|| format!("failed to move temp PDF into {}", path.display()));
    }

    Ok(pages.len())
}

#[cfg(target_family = "wasm")]
pub fn export_pdf_to_file(scene: &Scene, path: &Path, dark: bool, bg_hex: &str) -> Result<usize> {
    let pages = pdf_pages(scene);
    let page_w = pages[0].w.max(1.0);
    let page_h = pages[0].h.max(1.0);
    let svgs: Vec<String> = pages
        .iter()
        .map(|rect| export_slide_svg(scene, *rect, dark, bg_hex))
        .collect();
    let svgs_json = serde_json::to_string(&svgs).context("failed to encode slide SVGs")?;
    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("gpui-canvas");
    web_bridge::print_slides(&svgs_json, page_w, page_h, title, bg_hex)
        .map_err(|e| anyhow::anyhow!("browser PDF print failed: {e:?}"))?;
    Ok(pages.len())
}

/// Renders a single slide frame region as a self-contained SVG matching `render.rs` styling
/// (hand-drawn rough strokes, hachure/cross-hatch fills, dark/light color mapping, clipped bounds).
pub fn export_slide_svg(scene: &Scene, slide_rect: Rect, dark: bool, bg_hex: &str) -> String {
    let r = slide_rect.normalized();
    let w = r.w.max(1.0);
    let h = r.h.max(1.0);
    let cull_rect = r.expand(48.0);

    let mut out = String::new();
    out.push_str(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.1}" height="{h:.1}" viewBox="0 0 {w:.1} {h:.1}">"#,
    ));
    out.push('\n');
    out.push_str(&format!(
        r#"  <defs><clipPath id="slide-clip"><rect x="0" y="0" width="{w:.1}" height="{h:.1}"/></clipPath></defs>"#,
    ));
    out.push('\n');
    out.push_str(&format!(
        r#"  <rect x="0" y="0" width="{w:.1}" height="{h:.1}" fill="{bg_hex}"/>"#,
    ));
    out.push('\n');
    out.push_str(&format!(
        r#"  <g clip-path="url(#slide-clip)"><g transform="translate({:.1},{:.1})">"#,
        -r.x, -r.y,
    ));
    out.push('\n');

    for el in &scene.elements {
        if matches!(el.kind, ElementKind::Frame { .. }) {
            continue;
        }
        if !el.bounds().intersects(cull_rect) {
            continue;
        }
        write_element_svg_styled(&mut out, el, dark);
    }

    out.push_str("  </g></g>\n</svg>\n");
    out
}

fn svg_dash_attr_styled(style: StrokeStyle, sw: f32) -> String {
    match style {
        StrokeStyle::Solid => String::new(),
        StrokeStyle::Dashed => {
            format!(r#" stroke-dasharray="{:.1} {:.1}""#, sw * 3.8 + 3.0, sw * 2.2 + 2.0)
        }
        StrokeStyle::Dotted => {
            format!(r#" stroke-dasharray="{:.1} {:.1}""#, (sw * 0.5).max(1.0), sw * 2.2 + 2.0)
        }
    }
}

fn push_rough_line_d(d: &mut String, a: Vec2, b: Vec2, seed: u64, amp: f32) {
    let len = a.distance(b);
    let seg_amp = amp.min(len * 0.045);
    let mid = Vec2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
    let inv = if len > 1e-3 { 1.0 / len } else { 0.0 };
    let nx = -(b.y - a.y) * inv;
    let ny = (b.x - a.x) * inv;
    let cx = mid.x + nx * jitter(seed, 1) * seg_amp * 1.4;
    let cy = mid.y + ny * jitter(seed, 2) * seg_amp * 1.4;
    let ax = a.x + jitter(seed, 3) * seg_amp * 0.6;
    let ay = a.y + jitter(seed, 4) * seg_amp * 0.6;
    let bx = b.x + jitter(seed, 5) * seg_amp * 0.6;
    let by = b.y + jitter(seed, 6) * seg_amp * 0.6;
    d.push_str(&format!("M {ax:.2} {ay:.2} Q {cx:.2} {cy:.2} {bx:.2} {by:.2} "));
}

fn build_rough_rounded_rect_d(rect: Rect, radius: f32, seed: u64, amp: f32) -> String {
    let r = rect.normalized();
    let rad = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
    let l = r.left();
    let rt = r.right();
    let t = r.top();
    let b = r.bottom();

    let mut d = format!("M {:.2} {:.2} ", l + rad, t);
    let seg_edge = |d: &mut String, a: Vec2, z: Vec2, s: u64| {
        let len = a.distance(z);
        let seg_amp = amp.min(len * 0.045);
        let mid = Vec2::new((a.x + z.x) * 0.5, (a.y + z.y) * 0.5);
        let inv = if len > 1e-3 { 1.0 / len } else { 0.0 };
        let nx = -(z.y - a.y) * inv;
        let ny = (z.x - a.x) * inv;
        let cx = mid.x + nx * jitter(s, 1) * seg_amp * 1.35;
        let cy = mid.y + ny * jitter(s, 2) * seg_amp * 1.35;
        let zx = z.x + jitter(s, 3) * seg_amp * 0.35;
        let zy = z.y + jitter(s, 4) * seg_amp * 0.35;
        d.push_str(&format!("Q {cx:.2} {cy:.2} {zx:.2} {zy:.2} "));
    };
    let corner = |d: &mut String, c: Vec2, to: Vec2, s: u64| {
        let c_amp = (amp * 0.3).min(rad * 0.12);
        let cx = c.x + jitter(s, 5) * c_amp;
        let cy = c.y + jitter(s, 6) * c_amp;
        let tx = to.x + jitter(s, 7) * c_amp;
        let ty = to.y + jitter(s, 8) * c_amp;
        d.push_str(&format!("Q {cx:.2} {cy:.2} {tx:.2} {ty:.2} "));
    };

    seg_edge(&mut d, Vec2::new(l + rad, t), Vec2::new(rt - rad, t), seed);
    if rad > 0.5 {
        corner(&mut d, Vec2::new(rt, t), Vec2::new(rt, t + rad), seed.wrapping_add(11));
    }
    seg_edge(
        &mut d,
        Vec2::new(rt, t + rad),
        Vec2::new(rt, b - rad),
        seed.wrapping_add(23),
    );
    if rad > 0.5 {
        corner(&mut d, Vec2::new(rt, b), Vec2::new(rt - rad, b), seed.wrapping_add(37));
    }
    seg_edge(
        &mut d,
        Vec2::new(rt - rad, b),
        Vec2::new(l + rad, b),
        seed.wrapping_add(47),
    );
    if rad > 0.5 {
        corner(&mut d, Vec2::new(l, b), Vec2::new(l, b - rad), seed.wrapping_add(59));
    }
    seg_edge(
        &mut d,
        Vec2::new(l, b - rad),
        Vec2::new(l, t + rad),
        seed.wrapping_add(71),
    );
    if rad > 0.5 {
        corner(&mut d, Vec2::new(l, t), Vec2::new(l + rad, t), seed.wrapping_add(83));
    }
    d
}

fn build_rough_ellipse_d(rect: Rect, seed: u64) -> String {
    let r = rect.normalized();
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    let rx = r.w * 0.5;
    let ry = r.h * 0.5;
    let n = 12_usize;
    let amp = 0.018_f32;
    let cx_off = jitter(seed, 101) * 1.1;
    let cy_off = jitter(seed, 102) * 1.1;
    let phase = jitter(seed, 103) * 0.25;
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let angle = phase + (i as f32 / n as f32) * std::f32::consts::TAU;
        let rad_wobble = 1.0 + jitter(seed, i as u64 * 3) * amp;
        pts.push(Vec2::new(
            cx + cx_off + angle.cos() * rx * rad_wobble,
            cy + cy_off + angle.sin() * ry * rad_wobble,
        ));
    }
    let mut d = format!("M {:.2} {:.2} ", pts[0].x, pts[0].y);
    for i in 0..n {
        let p0 = pts[(i + n - 1) % n];
        let p1 = pts[i];
        let p2 = pts[(i + 1) % n];
        let p3 = pts[(i + 2) % n];
        let cp1x = p1.x + (p2.x - p0.x) / 6.0;
        let cp1y = p1.y + (p2.y - p0.y) / 6.0;
        let cp2x = p2.x - (p3.x - p1.x) / 6.0;
        let cp2y = p2.y - (p3.y - p1.y) / 6.0;
        d.push_str(&format!(
            "C {cp1x:.2} {cp1y:.2} {cp2x:.2} {cp2y:.2} {:.2} {:.2} ",
            p2.x, p2.y,
        ));
    }
    d.push('Z');
    d
}

fn write_rect_hachure_svg(
    out: &mut String,
    rect: Rect,
    radius: f32,
    stroke: &str,
    sw: f32,
    opacity: f32,
    seed: u64,
    cross_hatch: bool,
) {
    let r = rect.normalized();
    let pad = 3.0;
    if r.w < pad * 3.0 || r.h < pad * 3.0 {
        return;
    }
    let left = r.left() + pad;
    let right = r.right() - pad;
    let top = r.top() + pad;
    let w = right - left;
    let h = r.bottom() - pad - top;
    let corner_skip = (radius * 0.65).max(0.0);
    let spacing = 12.0_f32;
    if (w + h) / spacing > 120.0 {
        return;
    }
    let mut d = String::new();
    let mut c = spacing * 0.5 + corner_skip;
    let end_c = w + h - corner_skip;
    let mut idx = 0_u64;
    while c < end_c {
        let x1 = left + (c - h).max(0.0);
        let y1 = top + c.min(h);
        let x2 = left + c.min(w);
        let y2 = top + (c - w).max(0.0);
        let s = Vec2::new(x1, y1);
        let e = Vec2::new(x2, y2);
        if s.distance(e) > 2.0 {
            push_rough_line_d(&mut d, s, e, seed.wrapping_add(idx * 19 + 300), 1.1);
        }
        if cross_hatch {
            let s2 = Vec2::new(left + (right - x1), y1);
            let e2 = Vec2::new(left + (right - x2), y2);
            if s2.distance(e2) > 2.0 {
                push_rough_line_d(&mut d, s2, e2, seed.wrapping_add(idx * 23 + 700), 1.0);
            }
        }
        c += spacing;
        idx += 1;
    }
    if !d.is_empty() {
        let h_sw = (sw * 0.52).max(0.8);
        let h_op = opacity * 0.28;
        out.push_str(&format!(
            r#"    <path d="{d}" fill="none" stroke="{stroke}" stroke-width="{h_sw:.2}" stroke-linecap="round" stroke-opacity="{h_op:.3}"/>"#,
        ));
        out.push('\n');
    }
}

fn write_element_svg_styled(out: &mut String, el: &Element, dark: bool) {
    let stroke = format_hex(resolve_stroke_rgb(parse_hex_rgb(&el.style.stroke_color), dark));
    let sw = el.style.stroke_width.max(1.0);
    let opacity = el.style.opacity.clamp(0.1, 1.0);
    let rough = el.style.rough;
    let stroke_style = el.style.stroke_style;
    let seed = el.id.wrapping_add(17);
    let dash_attr = svg_dash_attr_styled(stroke_style, sw);
    let fill_opacity = match el.style.fill_style {
        FillStyle::Solid => if dark { 0.34 } else { 0.28 },
        FillStyle::Hachure | FillStyle::CrossHatch => if dark { 0.14 } else { 0.09 },
    } * opacity;

    match &el.kind {
        ElementKind::Rect { rect } => {
            let r = rect.normalized();
            let rad = if el.style.rounded { r.corner_radius() } else { 0.0 };
            if el.style.filled {
                out.push_str(&format!(
                    r#"    <rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{rad:.2}" ry="{rad:.2}" fill="{stroke}" fill-opacity="{fill_opacity:.3}" stroke="none"/>"#,
                    r.x, r.y, r.w, r.h,
                ));
                out.push('\n');
                if el.style.fill_style != FillStyle::Solid {
                    write_rect_hachure_svg(
                        out,
                        r,
                        rad,
                        &stroke,
                        sw,
                        opacity,
                        seed,
                        el.style.fill_style == FillStyle::CrossHatch,
                    );
                }
            }
            if (rough || stroke_style != StrokeStyle::Solid) && r.w > 2.0 && r.h > 2.0 {
                let passes: u64 = if rough && stroke_style == StrokeStyle::Solid { 2 } else { 1 };
                let amp = if rough { 2.1 } else { 0.0 };
                for pass in 0..passes {
                    let p_sw = if pass == 0 { sw } else { (sw * 0.65).max(0.8) };
                    let p_op = if pass == 0 { opacity } else { opacity * 0.55 };
                    let d = build_rough_rounded_rect_d(r, rad, seed.wrapping_add(pass * 97), amp);
                    out.push_str(&format!(
                        r#"    <path d="{d}" fill="none" stroke="{stroke}" stroke-width="{p_sw:.2}" stroke-linecap="round" stroke-linejoin="round" stroke-opacity="{p_op:.3}"{dash_attr}/>"#,
                    ));
                    out.push('\n');
                }
            } else {
                out.push_str(&format!(
                    r#"    <rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{rad:.2}" ry="{rad:.2}" fill="none" stroke="{stroke}" stroke-width="{sw:.2}" stroke-opacity="{opacity:.3}"/>"#,
                    r.x, r.y, r.w, r.h,
                ));
                out.push('\n');
            }
        }
        ElementKind::Diamond { rect } => {
            let r = rect.normalized();
            if r.w < 1.0 || r.h < 1.0 {
                return;
            }
            let cx = r.x + r.w * 0.5;
            let cy = r.y + r.h * 0.5;
            let verts = [
                Vec2::new(cx, r.top()),
                Vec2::new(r.right(), cy),
                Vec2::new(cx, r.bottom()),
                Vec2::new(r.left(), cy),
            ];
            if el.style.filled {
                out.push_str(&format!(
                    r#"    <polygon points="{cx:.2},{:.2} {:.2},{cy:.2} {cx:.2},{:.2} {:.2},{cy:.2}" fill="{stroke}" fill-opacity="{fill_opacity:.3}" stroke="none"/>"#,
                    r.top(),
                    r.right(),
                    r.bottom(),
                    r.left(),
                ));
                out.push('\n');
            }
            if rough {
                let passes: u64 = if stroke_style == StrokeStyle::Solid { 2 } else { 1 };
                for pass in 0..passes {
                    let p_sw = if pass == 0 { sw } else { (sw * 0.65).max(0.8) };
                    let p_op = if pass == 0 { opacity } else { opacity * 0.55 };
                    let mut d = String::new();
                    for i in 0..4 {
                        push_rough_line_d(
                            &mut d,
                            verts[i],
                            verts[(i + 1) % 4],
                            seed.wrapping_add(pass * 89 + i as u64 * 17),
                            1.8,
                        );
                    }
                    out.push_str(&format!(
                        r#"    <path d="{d}" fill="none" stroke="{stroke}" stroke-width="{p_sw:.2}" stroke-linecap="round" stroke-linejoin="round" stroke-opacity="{p_op:.3}"{dash_attr}/>"#,
                    ));
                    out.push('\n');
                }
            } else {
                out.push_str(&format!(
                    r#"    <polygon points="{cx:.2},{:.2} {:.2},{cy:.2} {cx:.2},{:.2} {:.2},{cy:.2}" fill="none" stroke="{stroke}" stroke-width="{sw:.2}" stroke-linejoin="round" stroke-opacity="{opacity:.3}"{dash_attr}/>"#,
                    r.top(),
                    r.right(),
                    r.bottom(),
                    r.left(),
                ));
                out.push('\n');
            }
        }
        ElementKind::Ellipse { rect } => {
            let r = rect.normalized();
            if r.w < 0.5 || r.h < 0.5 {
                return;
            }
            let cx = r.x + r.w * 0.5;
            let cy = r.y + r.h * 0.5;
            let rx = r.w * 0.5;
            let ry = r.h * 0.5;
            if el.style.filled {
                if rough {
                    let d = build_rough_ellipse_d(r, seed);
                    out.push_str(&format!(
                        r#"    <path d="{d}" fill="{stroke}" fill-opacity="{fill_opacity:.3}" stroke="none"/>"#,
                    ));
                } else {
                    out.push_str(&format!(
                        r#"    <ellipse cx="{cx:.2}" cy="{cy:.2}" rx="{rx:.2}" ry="{ry:.2}" fill="{stroke}" fill-opacity="{fill_opacity:.3}" stroke="none"/>"#,
                    ));
                }
                out.push('\n');
            }
            if rough {
                let passes: u64 = if stroke_style == StrokeStyle::Solid { 2 } else { 1 };
                for pass in 0..passes {
                    let p_sw = if pass == 0 { sw } else { (sw * 0.65).max(0.8) };
                    let p_op = if pass == 0 { opacity } else { opacity * 0.55 };
                    let d = build_rough_ellipse_d(r, seed.wrapping_add(pass * 53));
                    out.push_str(&format!(
                        r#"    <path d="{d}" fill="none" stroke="{stroke}" stroke-width="{p_sw:.2}" stroke-linecap="round" stroke-linejoin="round" stroke-opacity="{p_op:.3}"{dash_attr}/>"#,
                    ));
                    out.push('\n');
                }
            } else {
                out.push_str(&format!(
                    r#"    <ellipse cx="{cx:.2}" cy="{cy:.2}" rx="{rx:.2}" ry="{ry:.2}" fill="none" stroke="{stroke}" stroke-width="{sw:.2}" stroke-opacity="{opacity:.3}"{dash_attr}/>"#,
                ));
                out.push('\n');
            }
        }
        ElementKind::Freehand { points } => {
            if points.is_empty() {
                return;
            }
            if points.len() == 1 {
                let p = points[0];
                out.push_str(&format!(
                    r#"    <circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="{stroke}" fill-opacity="{opacity:.3}"/>"#,
                    p.x,
                    p.y,
                    sw * 0.5,
                ));
                out.push('\n');
                return;
            }
            let mut d = format!("M {:.2} {:.2}", points[0].x, points[0].y);
            for win in points.windows(2) {
                let mid = Vec2::new((win[0].x + win[1].x) * 0.5, (win[0].y + win[1].y) * 0.5);
                d.push_str(&format!(
                    " Q {:.2} {:.2} {:.2} {:.2}",
                    win[0].x, win[0].y, mid.x, mid.y
                ));
            }
            if let Some(last) = points.last() {
                d.push_str(&format!(" L {:.2} {:.2}", last.x, last.y));
            }
            out.push_str(&format!(
                r#"    <path d="{d}" fill="none" stroke="{stroke}" stroke-width="{sw:.2}" stroke-linecap="round" stroke-linejoin="round" stroke-opacity="{opacity:.3}"{dash_attr}/>"#,
            ));
            out.push('\n');
        }
        ElementKind::Arrow {
            start,
            end,
            arrow_start,
            arrowhead,
        } => {
            if start.distance(*end) < 0.5 {
                return;
            }
            if rough {
                let mut d = String::new();
                push_rough_line_d(&mut d, *start, *end, seed, 2.2);
                out.push_str(&format!(
                    r#"    <path d="{d}" fill="none" stroke="{stroke}" stroke-width="{sw:.2}" stroke-linecap="round" stroke-linejoin="round" stroke-opacity="{opacity:.3}"{dash_attr}/>"#,
                ));
                out.push('\n');
                let mut hd = String::new();
                if *arrow_start
                    && let Some((p1, p2)) = arrowhead_points(*end, *start, el.style.stroke_width)
                {
                    push_rough_line_d(&mut hd, p1, *start, seed.wrapping_add(31), 1.0);
                    push_rough_line_d(&mut hd, p2, *start, seed.wrapping_add(43), 1.0);
                }
                if *arrowhead
                    && let Some((p1, p2)) = arrowhead_points(*start, *end, el.style.stroke_width)
                {
                    push_rough_line_d(&mut hd, p1, *end, seed.wrapping_add(11), 1.0);
                    push_rough_line_d(&mut hd, p2, *end, seed.wrapping_add(23), 1.0);
                }
                if !hd.is_empty() {
                    out.push_str(&format!(
                        r#"    <path d="{hd}" fill="none" stroke="{stroke}" stroke-width="{sw:.2}" stroke-linecap="round" stroke-linejoin="round" stroke-opacity="{opacity:.3}"/>"#,
                    ));
                    out.push('\n');
                }
            } else {
                out.push_str(&format!(
                    r#"    <line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{stroke}" stroke-width="{sw:.2}" stroke-linecap="round" stroke-opacity="{opacity:.3}"{dash_attr}/>"#,
                    start.x, start.y, end.x, end.y,
                ));
                out.push('\n');
                if *arrow_start
                    && let Some((p1, p2)) = arrowhead_points(*end, *start, el.style.stroke_width)
                {
                    out.push_str(&format!(
                        r#"    <polyline points="{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}" fill="none" stroke="{stroke}" stroke-width="{sw:.2}" stroke-linecap="round" stroke-linejoin="round" stroke-opacity="{opacity:.3}"/>"#,
                        p1.x, p1.y, start.x, start.y, p2.x, p2.y,
                    ));
                    out.push('\n');
                }
                if *arrowhead
                    && let Some((p1, p2)) = arrowhead_points(*start, *end, el.style.stroke_width)
                {
                    out.push_str(&format!(
                        r#"    <polyline points="{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}" fill="none" stroke="{stroke}" stroke-width="{sw:.2}" stroke-linecap="round" stroke-linejoin="round" stroke-opacity="{opacity:.3}"/>"#,
                        p1.x, p1.y, end.x, end.y, p2.x, p2.y,
                    ));
                    out.push('\n');
                }
            }
        }
        ElementKind::Text {
            position,
            content,
            font_size,
        } => {
            let line_h = font_size * (TEXT_LINE_HEIGHT / TEXT_FONT_SIZE);
            let family = el.style.font_family.svg_family();
            let base_y = position.y + font_size * 0.95;
            out.push_str(&format!(
                r#"    <text xml:space="preserve" x="{:.2}" y="{base_y:.2}" fill="{stroke}" fill-opacity="{opacity:.3}" font-family="{family}" font-size="{font_size:.2}">"#,
                position.x,
            ));
            for (i, line) in content.split('\n').enumerate() {
                if line.is_empty() {
                    continue;
                }
                let ly = base_y + line_h * i as f32;
                out.push_str(&format!(
                    r#"<tspan x="{:.2}" y="{ly:.2}">{}</tspan>"#,
                    position.x,
                    escape_xml(line),
                ));
            }
            out.push_str("</text>\n");
        }
        ElementKind::Frame { .. } => {}
    }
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
        let path = dir.join("nested").join("scene.gcanvas");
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
        assert!(p1.ends_with("diagram-1.gcanvas"));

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
        assert!(p2.ends_with("diagram-2.gcanvas"));
        save_scene(&Scene::default(), &p2).expect("save s2");

        // Legacy `.json` scenes remain discoverable.
        let legacy = dir.join("diagram-3.json");
        save_scene(&Scene::default(), &legacy).expect("save legacy");
        let p4 = new_diagram_path(&dir);
        assert!(p4.ends_with("diagram-4.gcanvas"));

        // Write an invalid file that should be skipped cleanly.
        fs::write(dir.join("broken.gcanvas"), "not json").expect("write broken");
        fs::write(dir.join("settings.json"), "{}").expect("write settings");

        let list = list_saved_diagrams(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(list.len(), 3);
        assert!(list.iter().any(|d| d.name == "diagram-1" && d.element_count == 1));
        assert!(list.iter().any(|d| d.name == "diagram-2" && d.element_count == 0));
        assert!(list.iter().any(|d| d.name == "diagram-3" && d.element_count == 0));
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

    #[test]
    fn slide_svg_clips_hides_frames_and_matches_style() {
        let mut scene = Scene::default();
        let slide = Rect {
            x: 100.0,
            y: 50.0,
            w: 960.0,
            h: 540.0,
        };
        scene.push_element(
            ElementKind::Frame {
                rect: slide,
                title: "Slide 1".into(),
            },
            Style::default(),
        );
        scene.push_element(
            ElementKind::Rect {
                rect: Rect {
                    x: 140.0,
                    y: 90.0,
                    w: 180.0,
                    h: 80.0,
                },
            },
            Style {
                stroke_color: "#1e1e1e".into(),
                stroke_width: 2.0,
                filled: true,
                fill_style: FillStyle::Hachure,
                rough: true,
                rounded: true,
                ..Style::default()
            },
        );
        // Outside slide — should be excluded.
        scene.push_element(
            ElementKind::Ellipse {
                rect: Rect {
                    x: 2000.0,
                    y: 2000.0,
                    w: 80.0,
                    h: 60.0,
                },
            },
            Style::default(),
        );
        scene.push_element(
            ElementKind::Text {
                position: Vec2::new(160.0, 120.0),
                content: "Line 1\n\nLine 3  spaced".into(),
                font_size: 20.0,
            },
            Style::default(),
        );

        let svg = export_slide_svg(&scene, slide, true, "#121212");
        assert!(svg.contains(r#"viewBox="0 0 960.0 540.0""#));
        assert!(svg.contains(r#"translate(-100.0,-50.0)"#));
        assert!(svg.contains(r#"clip-path="url(#slide-clip)""#));
        assert!(!svg.contains("Slide 1"));
        assert!(!svg.contains("<ellipse"));
        assert!(svg.contains("#f1f1f4"));
        assert!(svg.contains("xml:space=\"preserve\""));
        assert!(svg.contains("Line 3  spaced"));
        assert!(svg.contains("Q "));
    }

    #[test]
    fn default_pdf_path_uses_pdf_extension() {
        assert_eq!(
            default_pdf_path(Path::new("/tmp/deck.gcanvas")),
            PathBuf::from("/tmp/deck.pdf")
        );
    }

    #[test]
    fn export_pdf_creates_multipage_pdf() {
        if Command::new("rsvg-convert").arg("--version").output().is_err() {
            return;
        }
        let mut scene = Scene::default();
        scene.push_element(
            ElementKind::Frame {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 960.0,
                    h: 540.0,
                },
                title: "Slide 1".into(),
            },
            Style::default(),
        );
        scene.push_element(
            ElementKind::Frame {
                rect: Rect {
                    x: 1100.0,
                    y: 0.0,
                    w: 960.0,
                    h: 540.0,
                },
                title: "Slide 2".into(),
            },
            Style::default(),
        );
        scene.push_element(
            ElementKind::Text {
                position: Vec2::new(60.0, 60.0),
                content: "Hello ΔΣ → ∞".into(),
                font_size: 28.0,
            },
            Style::default(),
        );
        let out = std::env::temp_dir().join(format!("gpui-canvas-pdf-test-{}.pdf", std::process::id()));
        let pages = export_pdf_to_file(&scene, &out, false, "#ffffff").expect("pdf export");
        assert_eq!(pages, 2);
        let bytes = fs::read(&out).expect("read pdf");
        let _ = fs::remove_file(&out);
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(bytes.len() > 1000);
    }
}
