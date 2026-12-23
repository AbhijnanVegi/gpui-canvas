use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;

use crate::time::{Duration, Instant};

use gpui::{
    Bounds, ClipboardItem, Context, CursorStyle, DispatchPhase, ElementInputHandler,
    EntityInputHandler, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    KeyUpEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, PinchEvent,
    Pixels, Point, Render, ScrollEvent, Styled, TouchDragEvent, TouchPhase, UTF16Selection,
    Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::geometry::{Rect, Vec2, Viewport, constrain_square, snap_angle_45};
use crate::hit_test::{
    Handle, SnapGuide, apply_resize_handle, compute_snap, hit_test_handles, hit_test_marquee,
    hit_test_scene,
};
use crate::io::{
    AppSettings, FileStamp, SavedDiagram, default_pdf_path, default_svg_path, delete_scene,
    diagrams_dir, export_elements_svg, export_pdf_to_file, export_svg_to_file, file_stamp,
    list_saved_diagrams, load_scene, load_settings, new_diagram_path, parse_clipboard_elements,
    save_scene, save_settings, scene_exists, serialize_clipboard_elements,
};
use crate::render::{
    ActiveTextRender, CanvasTheme, RenderSnapshot, canvas_layer, selection_pad_world,
};
use crate::scene::{
    AlignOp, Element, ElementKind, FillStyle, FontFamily, History, Scene, StrokeStyle, Style,
    TEXT_FONT_SIZE, Tool, format_hex,
};
use crate::ui;

const FREEHAND_MIN_DIST_PX: f32 = 2.0;
const DOUBLE_CLICK_WINDOW: Duration = Duration::from_millis(350);
const DOUBLE_CLICK_MAX_DIST_PX: f32 = 6.0;
const PASTE_STEP: f32 = 24.0;

#[derive(Debug, Clone)]
enum DragAction {
    Pan {
        last_screen: Vec2,
    },
    MoveSelection {
        ids: Vec<u64>,
        last_world: Vec2,
        moved: bool,
        pre_drag_snapshot: Vec<Element>,
        unsnapped_bounds: Rect,
        snap_offset: Vec2,
    },
    ResizeElement {
        id: u64,
        handle: Handle,
        original: Element,
        original_bounds: Rect,
        pre_drag_snapshot: Vec<Element>,
        changed: bool,
    },
    Marquee {
        start: Vec2,
        current: Vec2,
        additive: bool,
        base_selection: Vec<u64>,
    },
    DrawRect {
        start: Vec2,
        current: Vec2,
    },
    DrawDiamond {
        start: Vec2,
        current: Vec2,
    },
    DrawEllipse {
        start: Vec2,
        current: Vec2,
    },
    DrawFreehand {
        points: Vec<Vec2>,
    },
    DrawArrow {
        start: Vec2,
        current: Vec2,
    },
    DrawFrame {
        start: Vec2,
        current: Vec2,
    },
    Erase {
        marked_ids: Vec<u64>,
        trail: Vec<Vec2>,
    },
}

#[derive(Debug, Clone)]
struct CameraAnim {
    from: Viewport,
    to: Viewport,
    started_at: Instant,
    duration: Duration,
}

#[derive(Debug, Clone)]
pub struct PresentationState {
    pub slides: Vec<(u64, Rect, String)>,
    pub index: usize,
    pub saved_viewport: Viewport,
}

#[derive(Debug, Clone)]
struct TextEditState {
    editing_id: Option<u64>,
    position: Vec2,
    content: String,
    marked_range: Option<Range<usize>>,
    font_size: f32,
    style: Style,
    is_frame_title: bool,
}

fn byte_to_utf16(s: &str, byte_idx: usize) -> usize {
    let clamped = byte_idx.min(s.len());
    s[..clamped].encode_utf16().count()
}

fn utf16_to_byte(s: &str, utf16_idx: usize) -> usize {
    let mut u16_count = 0;
    for (byte_idx, ch) in s.char_indices() {
        if u16_count >= utf16_idx {
            return byte_idx;
        }
        u16_count += ch.len_utf16();
    }
    s.len()
}

fn utf16_range_to_bytes(s: &str, range: Range<usize>) -> Range<usize> {
    let start = utf16_to_byte(s, range.start);
    let end = utf16_to_byte(s, range.end).max(start);
    start..end
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub is_error: bool,
    expires_at: Instant,
}

pub struct CanvasApp {
    pub focus_handle: FocusHandle,
    pub scene: Scene,
    pub history: History,
    pub tool: Tool,
    pub tool_locked: bool,
    pub style: Style,
    pub arrowhead_default: bool,
    pub arrow_start_default: bool,
    pub text_font_size_default: f32,
    pub selected_ids: Vec<u64>,
    pub hovered_id: Option<u64>,
    pub hovered_handle: Option<Handle>,
    pub file_path: PathBuf,
    pub dirty: bool,
    pub menu_open: bool,
    pub help_open: bool,
    pub mobile_inspector_open: bool,
    pub recent_diagrams: Vec<SavedDiagram>,
    pub dark_mode: bool,
    pub show_grid: bool,
    pub auto_reload: bool,
    pub presentation: Option<PresentationState>,
    camera_anim: Option<CameraAnim>,
    snap_guides: Vec<SnapGuide>,
    last_disk_stamp: Option<FileStamp>,
    warned_disk_stamp: Option<FileStamp>,
    pub toast: Option<Toast>,
    pub last_viewport_size: Vec2,
    last_mouse_screen: Vec2,
    space_held: bool,
    drag: Option<DragAction>,
    text_edit: Option<TextEditState>,
    last_click: Option<(Instant, Vec2, Option<u64>)>,
    internal_clipboard: Vec<Element>,
    paste_count: u32,
}

impl Focusable for CanvasApp {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for CanvasApp {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let edit = self.text_edit.as_ref()?;
        let range = utf16_range_to_bytes(&edit.content, range_utf16);
        *adjusted_range = Some(byte_to_utf16(&edit.content, range.start)..byte_to_utf16(&edit.content, range.end));
        Some(edit.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let edit = self.text_edit.as_ref()?;
        let end = edit.content.encode_utf16().count();
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let edit = self.text_edit.as_ref()?;
        let r = edit.marked_range.as_ref()?;
        Some(byte_to_utf16(&edit.content, r.start)..byte_to_utf16(&edit.content, r.end))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        if let Some(edit) = &mut self.text_edit {
            edit.marked_range = None;
        }
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(edit) = &mut self.text_edit else {
            return;
        };
        let range = if let Some(r16) = range_utf16 {
            utf16_range_to_bytes(&edit.content, r16)
        } else if let Some(mr) = edit.marked_range.take() {
            let s = mr.start.min(edit.content.len());
            let e = mr.end.min(edit.content.len()).max(s);
            s..e
        } else {
            let end = edit.content.len();
            end..end
        };
        edit.marked_range = None;
        let clean = text.replace("\r\n", "\n").replace('\r', "\n");
        if edit.is_frame_title && clean.contains('\n') {
            let head = clean.split('\n').next().unwrap_or("");
            edit.content.replace_range(range, head);
            self.commit_text_edit();
        } else {
            edit.content.replace_range(range, &clean);
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(edit) = &mut self.text_edit else {
            return;
        };
        let range = if let Some(r16) = range_utf16 {
            utf16_range_to_bytes(&edit.content, r16)
        } else if let Some(mr) = edit.marked_range.take() {
            let s = mr.start.min(edit.content.len());
            let e = mr.end.min(edit.content.len()).max(s);
            s..e
        } else {
            let end = edit.content.len();
            end..end
        };
        let clean = new_text.replace("\r\n", "\n").replace('\r', "\n");
        let start = range.start;
        edit.content.replace_range(range, &clean);
        edit.marked_range = if clean.is_empty() {
            None
        } else {
            Some(start..(start + clean.len()))
        };
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let edit = self.text_edit.as_ref()?;
        let vp = self.scene.viewport;
        let origin = vp.world_to_screen(edit.position);
        let h = (edit.font_size * 1.3 * vp.zoom).clamp(16.0, 200.0);
        Some(Bounds::new(
            gpui::point(px(origin.x), px(origin.y)),
            gpui::size(px(2.0), px(h)),
        )
        .intersect(&element_bounds))
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let edit = self.text_edit.as_ref()?;
        Some(edit.content.encode_utf16().count())
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let edit = self.text_edit.as_ref()?;
        Some(edit.content.encode_utf16().count())
    }

    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        self.text_edit.is_some()
    }
}

impl CanvasApp {
    pub fn new(file_path: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let (scene, toast) = if scene_exists(&file_path) {
            match load_scene(&file_path) {
                Ok(s) => (
                    s,
                    Some(Toast {
                        message: format!("Loaded {}", file_name(&file_path)),
                        is_error: false,
                        expires_at: Instant::now() + Duration::from_secs(3),
                    }),
                ),
                Err(err) => (
                    Scene::default(),
                    Some(Toast {
                        message: format!("Load failed: {err}"),
                        is_error: true,
                        expires_at: Instant::now() + Duration::from_secs(5),
                    }),
                ),
            }
        } else {
            (Scene::default(), None)
        };

        let settings = load_settings();
        let last_disk_stamp = file_stamp(&file_path);

        // Lightweight background watcher for AI/external file edits (native only).
        #[cfg(not(target_family = "wasm"))]
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(350))
                    .await;
                let alive = this
                    .update(cx, |app, cx| app.poll_disk_changes(cx))
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();

        Self {
            focus_handle,
            scene,
            history: History::default(),
            tool: Tool::Select,
            tool_locked: false,
            style: Style::default(),
            arrowhead_default: true,
            arrow_start_default: false,
            text_font_size_default: TEXT_FONT_SIZE,
            selected_ids: Vec::new(),
            hovered_id: None,
            hovered_handle: None,
            file_path,
            dirty: false,
            menu_open: false,
            help_open: false,
            mobile_inspector_open: false,
            recent_diagrams: Vec::new(),
            dark_mode: settings.dark_mode,
            show_grid: settings.show_grid,
            auto_reload: settings.auto_reload,
            presentation: None,
            camera_anim: None,
            snap_guides: Vec::new(),
            last_disk_stamp,
            warned_disk_stamp: None,
            toast,
            last_viewport_size: Vec2::new(1280.0, 800.0),
            last_mouse_screen: Vec2::new(640.0, 400.0),
            space_held: false,
            drag: None,
            text_edit: None,
            last_click: None,
            internal_clipboard: Vec::new(),
            paste_count: 0,
        }
    }

    pub fn theme(&self) -> CanvasTheme {
        if self.dark_mode {
            CanvasTheme::dark()
        } else {
            CanvasTheme::light()
        }
    }

    pub fn active_toast(&self) -> Option<&Toast> {
        self.toast.as_ref().filter(|t| Instant::now() < t.expires_at)
    }

    pub fn is_editing_text(&self) -> bool {
        self.text_edit.is_some()
    }

    pub fn is_compact_viewport(&self) -> bool {
        self.last_viewport_size.x > 0.0 && self.last_viewport_size.x < 768.0
    }

    pub fn is_narrow_phone(&self) -> bool {
        self.last_viewport_size.x > 0.0 && self.last_viewport_size.x < 480.0
    }

    fn presentation_padding(&self) -> f32 {
        if self.is_compact_viewport() { 12.0 } else { 48.0 }
    }

    pub fn toggle_mobile_inspector(&mut self, cx: &mut Context<Self>) {
        self.mobile_inspector_open = !self.mobile_inspector_open;
        if self.mobile_inspector_open {
            self.menu_open = false;
            self.help_open = false;
        }
        cx.notify();
    }

    pub fn has_inspector_content(&self) -> bool {
        !self.selected_ids.is_empty()
            || !matches!(self.tool, Tool::Select | Tool::Hand | Tool::Eraser)
    }

    pub fn show_inspector(&self) -> bool {
        self.presentation.is_none()
            && !self.menu_open
            && !self.help_open
            && !self.is_editing_text()
            && if self.is_compact_viewport() {
                self.mobile_inspector_open
            } else {
                self.has_inspector_content()
            }
    }

    pub fn is_presenting(&self) -> bool {
        self.presentation.is_some()
    }

    pub fn slide_count(&self) -> usize {
        self.scene
            .elements
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Frame { .. }))
            .count()
    }

    pub fn start_presentation(&mut self, cx: &mut Context<Self>) {
        if self.text_edit.is_some() {
            self.commit_text_edit();
        }
        self.menu_open = false;
        self.drag = None;
        self.hovered_id = None;
        self.hovered_handle = None;

        let slides = self.scene.slides();
        if slides.is_empty() {
            self.show_toast("Add a Frame (F / 7) to create slides first", false);
            cx.notify();
            return;
        }

        // Start on the selected frame if one is selected, otherwise slide 1.
        let initial_idx = self
            .selected_ids
            .first()
            .and_then(|id| slides.iter().position(|(sid, _, _)| sid == id))
            .unwrap_or(0);

        let saved_viewport = self.scene.viewport;
        let target_vp = Viewport::fit_rect(
            slides[initial_idx].1,
            self.last_viewport_size,
            self.presentation_padding(),
        );
        self.presentation = Some(PresentationState {
            slides,
            index: initial_idx,
            saved_viewport,
        });
        self.animate_camera_to(target_vp, 280);
        cx.notify();
    }

    pub fn exit_presentation(&mut self, cx: &mut Context<Self>) {
        let Some(pres) = self.presentation.take() else {
            return;
        };
        self.animate_camera_to(pres.saved_viewport, 240);
        cx.notify();
    }

    pub fn present_next(&mut self, cx: &mut Context<Self>) {
        let pad = self.presentation_padding();
        let Some(pres) = &mut self.presentation else {
            return;
        };
        if pres.index + 1 < pres.slides.len() {
            pres.index += 1;
            let rect = pres.slides[pres.index].1;
            let target = Viewport::fit_rect(rect, self.last_viewport_size, pad);
            self.animate_camera_to(target, 280);
            cx.notify();
        }
    }

    pub fn present_prev(&mut self, cx: &mut Context<Self>) {
        let pad = self.presentation_padding();
        let Some(pres) = &mut self.presentation else {
            return;
        };
        if pres.index > 0 {
            pres.index -= 1;
            let rect = pres.slides[pres.index].1;
            let target = Viewport::fit_rect(rect, self.last_viewport_size, pad);
            self.animate_camera_to(target, 280);
            cx.notify();
        }
    }

    pub fn present_goto(&mut self, index: usize, cx: &mut Context<Self>) {
        let pad = self.presentation_padding();
        let Some(pres) = &mut self.presentation else {
            return;
        };
        if index < pres.slides.len() && index != pres.index {
            pres.index = index;
            let rect = pres.slides[pres.index].1;
            let target = Viewport::fit_rect(rect, self.last_viewport_size, pad);
            self.animate_camera_to(target, 280);
            cx.notify();
        }
    }

    fn animate_camera_to(&mut self, to: Viewport, duration_ms: u64) {
        self.camera_anim = Some(CameraAnim {
            from: self.scene.viewport,
            to,
            started_at: Instant::now(),
            duration: Duration::from_millis(duration_ms),
        });
    }

    pub fn toggle_menu(&mut self, cx: &mut Context<Self>) {
        self.menu_open = !self.menu_open;
        if self.is_presenting() {
            return;
        }

        if self.menu_open {
            self.refresh_recent_diagrams();
        }
        cx.notify();
    }

    pub fn refresh_recent_diagrams(&mut self) {
        let dir = self
            .file_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(diagrams_dir);
        let mut items = list_saved_diagrams(&dir);
        let default_dir = diagrams_dir();
        if default_dir != dir {
            for item in list_saved_diagrams(&default_dir) {
                if !items.iter().any(|existing| existing.path == item.path) {
                    items.push(item);
                }
            }
            items.sort_by(|a, b| {
                b.modified_secs
                    .cmp(&a.modified_secs)
                    .then_with(|| a.name.cmp(&b.name))
            });
        }
        self.recent_diagrams = items;
    }

    fn autosave_if_dirty(&mut self) {
        if self.text_edit.is_some() {
            self.commit_text_edit();
        }
        if self.dirty && save_scene(&self.scene, &self.file_path).is_ok() {
            self.dirty = false;
            self.last_disk_stamp = file_stamp(&self.file_path);
            self.warned_disk_stamp = None;
        }
    }

    pub fn new_diagram(&mut self, cx: &mut Context<Self>) {
        self.autosave_if_dirty();
        let dir = self
            .file_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(diagrams_dir);
        self.file_path = new_diagram_path(&dir);
        self.scene = Scene::default();
        self.history.clear();
        self.selected_ids.clear();
        self.hovered_id = None;
        self.hovered_handle = None;
        self.drag = None;
        self.dirty = false;
        self.last_disk_stamp = None;
        self.warned_disk_stamp = None;
        self.menu_open = false;
        self.tool = Tool::Select;
        self.show_toast(format!("New diagram {}", file_name(&self.file_path)), false);
        cx.notify();
    }

    pub fn open_diagram(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if path == self.file_path {
            self.menu_open = false;
            cx.notify();
            return;
        }
        self.autosave_if_dirty();
        match load_scene(&path) {
            Ok(scene) => {
                self.file_path = path;
                self.scene = scene;
                self.history.clear();
                self.selected_ids.clear();
                self.hovered_id = None;
                self.hovered_handle = None;
                self.drag = None;
                self.text_edit = None;
                self.dirty = false;
                self.last_disk_stamp = file_stamp(&self.file_path);
                self.warned_disk_stamp = None;
                self.menu_open = false;
                self.show_toast(format!("Opened {}", file_name(&self.file_path)), false);
            }
            Err(err) => {
                self.show_toast(format!("Open failed: {err}"), true);
            }
        }
        cx.notify();
    }

    pub fn delete_saved_diagram(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if path == self.file_path {
            return;
        }
        match delete_scene(&path) {
            Ok(()) => {
                self.refresh_recent_diagrams();
                self.show_toast(format!("Deleted {}", file_name(&path)), false);
            }
            Err(err) => {
                self.show_toast(format!("Delete failed: {err}"), true);
            }
        }
        cx.notify();
    }

    #[cfg(target_family = "wasm")]
    pub fn download_diagram(&mut self, cx: &mut Context<Self>) {
        if self.text_edit.is_some() {
            self.commit_text_edit();
        }
        match crate::io::download_scene_file(&self.scene, &self.file_path) {
            Ok(()) => {
                self.show_toast(format!("Downloaded {}", file_name(&self.file_path)), false);
            }
            Err(err) => {
                self.show_toast(format!("Download failed: {err}"), true);
            }
        }
        self.menu_open = false;
        cx.notify();
    }

    #[cfg(target_family = "wasm")]
    pub fn open_file_picker(&mut self, cx: &mut Context<Self>) {
        self.menu_open = false;
        let weak = cx.weak_entity();
        let mut async_cx = cx.to_async();
        crate::io::pick_scene_file(move |name, raw| {
            let _ = weak.update(&mut async_cx, |app, cx| {
                app.import_scene_json(&name, &raw, cx);
            });
        });
        cx.notify();
    }

    #[cfg(target_family = "wasm")]
    pub fn import_scene_json(&mut self, name: &str, raw: &str, cx: &mut Context<Self>) {
        let path = diagrams_dir().join(name);
        match crate::io::parse_scene_json(raw, &path) {
            Ok(scene) => {
                self.autosave_if_dirty();
                self.file_path = path;
                self.scene = scene;
                self.history.clear();
                self.selected_ids.clear();
                self.hovered_id = None;
                self.hovered_handle = None;
                self.drag = None;
                self.text_edit = None;
                self.dirty = false;
                let _ = save_scene(&self.scene, &self.file_path);
                self.refresh_recent_diagrams();
                self.show_toast(format!("Imported {}", file_name(&self.file_path)), false);
            }
            Err(err) => {
                self.show_toast(format!("Import failed: {err}"), true);
            }
        }
        cx.notify();
    }

    pub fn clear_canvas(&mut self, cx: &mut Context<Self>) {
        if !self.scene.elements.is_empty() {
            self.record_history();
            self.scene.elements.clear();
            self.selected_ids.clear();
            self.hovered_id = None;
            self.hovered_handle = None;
            self.dirty = true;
            self.show_toast("Canvas cleared", false);
        }
        self.menu_open = false;
        cx.notify();
    }

    pub fn show_toast(&mut self, message: impl Into<String>, is_error: bool) {
        self.toast = Some(Toast {
            message: message.into(),
            is_error,
            expires_at: Instant::now() + Duration::from_secs(if is_error { 5 } else { 3 }),
        });
    }

    pub fn set_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        if self.text_edit.is_some() {
            self.commit_text_edit();
        }
        self.tool = tool;
        self.drag = None;
        self.hovered_handle = None;
        cx.notify();
    }

    pub fn toggle_tool_lock(&mut self, cx: &mut Context<Self>) {
        self.tool_locked = !self.tool_locked;
        self.show_toast(
            if self.tool_locked {
                "Tool lock on"
            } else {
                "Tool lock off"
            },
            false,
        );
        cx.notify();
    }

    pub fn set_stroke_color(&mut self, rgb: u32, cx: &mut Context<Self>) {
        let hex = format_hex(rgb);
        self.style.stroke_color = hex.clone();
        if let Some(edit) = &mut self.text_edit {
            edit.style.stroke_color = hex.clone();
        }
        if !self.selected_ids.is_empty() && self.text_edit.is_none() {
            self.record_history();
            let ids = self.selected_ids.clone();
            for id in ids {
                if let Some(el) = self.scene.find_mut(id) {
                    el.style.stroke_color = hex.clone();
                }
            }
            self.dirty = true;
        }
        cx.notify();
    }

    pub fn set_stroke_width(&mut self, width: f32, cx: &mut Context<Self>) {
        self.style.stroke_width = width;
        if !self.selected_ids.is_empty() {
            self.record_history();
            let ids = self.selected_ids.clone();
            for id in ids {
                if let Some(el) = self.scene.find_mut(id) {
                    el.style.stroke_width = width;
                }
            }
            self.dirty = true;
        }
        cx.notify();
    }

    pub fn toggle_fill(&mut self, cx: &mut Context<Self>) {
        let next = !self.style.filled;
        self.style.filled = next;
        if !self.selected_ids.is_empty() {
            self.record_history();
            let ids = self.selected_ids.clone();
            for id in ids {
                if let Some(el) = self.scene.find_mut(id) {
                    el.style.filled = next;
                }
            }
            self.dirty = true;
        }
        cx.notify();
    }

    pub fn toggle_rough(&mut self, cx: &mut Context<Self>) {
        let next = !self.style.rough;
        self.style.rough = next;
        if !self.selected_ids.is_empty() {
            self.record_history();
            let ids = self.selected_ids.clone();
            for id in ids {
                if let Some(el) = self.scene.find_mut(id) {
                    el.style.rough = next;
                }
            }
            self.dirty = true;
        }
        cx.notify();
    }

    pub fn set_font_family(&mut self, family: FontFamily, cx: &mut Context<Self>) {
        self.style.font_family = family;
        if let Some(edit) = &mut self.text_edit {
            edit.style.font_family = family;
        }
        if !self.selected_ids.is_empty() && self.text_edit.is_none() {
            self.record_history();
            let ids = self.selected_ids.clone();
            for id in ids {
                if let Some(el) = self.scene.find_mut(id) {
                    el.style.font_family = family;
                }
            }
            self.dirty = true;
        }
        cx.notify();
    }

    pub fn selected_is_text(&self) -> bool {
        self.selected_ids.iter().any(|id| {
            self.scene
                .find(*id)
                .is_some_and(|el| matches!(el.kind, ElementKind::Text { .. }))
        })
    }

    pub fn toggle_arrowhead(&mut self, cx: &mut Context<Self>) {
        let next = !self.arrowhead_default;
        self.arrowhead_default = next;
        let arrow_ids: Vec<u64> = self
            .selected_ids
            .iter()
            .copied()
            .filter(|id| {
                matches!(
                    self.scene.find(*id).map(|e| &e.kind),
                    Some(ElementKind::Arrow { .. })
                )
            })
            .collect();
        if !arrow_ids.is_empty() {
            self.record_history();
            for id in arrow_ids {
                if let Some(el) = self.scene.find_mut(id)
                    && let ElementKind::Arrow { arrowhead, .. } = &mut el.kind
                {
                    *arrowhead = next;
                }
            }
            self.dirty = true;
        }
        cx.notify();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        self.persist_settings();
        cx.notify();
    }

    pub fn toggle_grid(&mut self, cx: &mut Context<Self>) {
        self.show_grid = !self.show_grid;
        self.persist_settings();
        self.show_toast(
            if self.show_grid {
                "Dot grid shown"
            } else {
                "Dot grid hidden"
            },
            false,
        );
        cx.notify();
    }

    pub fn toggle_help(&mut self, cx: &mut Context<Self>) {
        self.help_open = !self.help_open;
        if self.help_open {
            self.menu_open = false;
        }
        cx.notify();
    }

    pub fn toggle_auto_reload(&mut self, cx: &mut Context<Self>) {
        self.auto_reload = !self.auto_reload;
        self.persist_settings();
        if self.auto_reload {
            self.warned_disk_stamp = None;
            #[cfg(not(target_family = "wasm"))]
            self.poll_disk_changes(cx);
        }
        self.show_toast(
            if self.auto_reload {
                "Live reload on"
            } else {
                "Live reload off"
            },
            false,
        );
        cx.notify();
    }

    #[cfg(not(target_family = "wasm"))]
    fn poll_disk_changes(&mut self, cx: &mut Context<Self>) {
        // Refresh the library list automatically if the hamburger menu is open.
        if self.menu_open {
            self.refresh_recent_diagrams();
            cx.notify();
        }
        if !self.auto_reload {
            return;
        }
        let Some(stamp) = file_stamp(&self.file_path) else {
            return;
        };
        if self.last_disk_stamp == Some(stamp) {
            return;
        }
        // Avoid fighting mid-drag or mid-typing edits.
        if self.drag.is_some() || self.text_edit.is_some() {
            return;
        }
        if self.dirty {
            if self.warned_disk_stamp != Some(stamp) {
                self.warned_disk_stamp = Some(stamp);
                self.show_toast(
                    "Changed on disk — Ctrl+O to reload or Ctrl+S to overwrite",
                    true,
                );
                cx.notify();
            }
            return;
        }

        // Attempt to parse; if the writer is mid-flush (invalid JSON), retry on next tick silently.
        let Ok(loaded) = load_scene(&self.file_path) else {
            return;
        };

        let is_first_appearance = self.last_disk_stamp.is_none();
        self.last_disk_stamp = Some(stamp);
        self.warned_disk_stamp = None;

        if !is_first_appearance && loaded.elements == self.scene.elements {
            return;
        }

        // Push previous elements to Undo so any unwanted external edit can be undone with Ctrl+Z!
        self.history.record(self.scene.elements.clone());
        let saved_vp = self.scene.viewport;
        self.scene.elements = loaded.elements;
        self.scene.next_id = loaded.next_id;
        self.scene.repair_next_id();
        self.scene.viewport = saved_vp;
        self.selected_ids
            .retain(|id| self.scene.find(*id).is_some());
        self.hovered_id = None;
        self.hovered_handle = None;

        // Keep Presentation Mode synced live if slide frames were added, edited, or removed!
        if let Some(pres) = &mut self.presentation {
            let next_slides = self.scene.slides();
            if next_slides.is_empty() {
                let restore = pres.saved_viewport;
                self.presentation = None;
                self.animate_camera_to(restore, 220);
            } else {
                let idx = pres.index.min(next_slides.len() - 1);
                let rect = next_slides[idx].1;
                pres.slides = next_slides;
                pres.index = idx;
                let pad = if self.last_viewport_size.x > 0.0 && self.last_viewport_size.x < 768.0 {
                    12.0
                } else {
                    48.0
                };
                let target = Viewport::fit_rect(rect, self.last_viewport_size, pad);
                self.animate_camera_to(target, 220);
            }
        }

        self.show_toast(format!("Reloaded {}", file_name(&self.file_path)), false);
        cx.notify();
    }

    fn persist_settings(&mut self) {
        if let Err(err) = save_settings(&AppSettings {
            dark_mode: self.dark_mode,
            show_grid: self.show_grid,
            auto_reload: self.auto_reload,
        }) {
            self.show_toast(format!("Failed to save settings: {err}"), true);
        }
    }

    pub fn set_fill_style(&mut self, fill_style: FillStyle, cx: &mut Context<Self>) {
        self.style.filled = true;
        self.style.fill_style = fill_style;
        if !self.selected_ids.is_empty() {
            self.record_history();
            let ids = self.selected_ids.clone();
            for id in ids {
                if let Some(el) = self.scene.find_mut(id) {
                    el.style.filled = true;
                    el.style.fill_style = fill_style;
                }
            }
            self.dirty = true;
        }
        cx.notify();
    }

    pub fn set_stroke_style(&mut self, stroke_style: StrokeStyle, cx: &mut Context<Self>) {
        self.style.stroke_style = stroke_style;
        if !self.selected_ids.is_empty() {
            self.record_history();
            let ids = self.selected_ids.clone();
            for id in ids {
                if let Some(el) = self.scene.find_mut(id) {
                    el.style.stroke_style = stroke_style;
                }
            }
            self.dirty = true;
        }
        cx.notify();
    }

    pub fn set_rounded(&mut self, rounded: bool, cx: &mut Context<Self>) {
        self.style.rounded = rounded;
        if !self.selected_ids.is_empty() {
            self.record_history();
            let ids = self.selected_ids.clone();
            for id in ids {
                if let Some(el) = self.scene.find_mut(id) {
                    el.style.rounded = rounded;
                }
            }
            self.dirty = true;
        }
        cx.notify();
    }

    pub fn set_opacity(&mut self, opacity: f32, cx: &mut Context<Self>) {
        let clamped = opacity.clamp(0.1, 1.0);
        self.style.opacity = clamped;
        if !self.selected_ids.is_empty() {
            self.record_history();
            let ids = self.selected_ids.clone();
            for id in ids {
                if let Some(el) = self.scene.find_mut(id) {
                    el.style.opacity = clamped;
                }
            }
            self.dirty = true;
        }
        cx.notify();
    }

    pub fn set_text_font_size(&mut self, size_px: f32, cx: &mut Context<Self>) {
        self.text_font_size_default = size_px;
        if let Some(edit) = &mut self.text_edit
            && !edit.is_frame_title
        {
            edit.font_size = size_px;
        }
        if !self.selected_ids.is_empty() && self.text_edit.is_none() {
            let text_ids: Vec<u64> = self
                .selected_ids
                .iter()
                .copied()
                .filter(|id| {
                    matches!(
                        self.scene.find(*id).map(|e| &e.kind),
                        Some(ElementKind::Text { .. })
                    )
                })
                .collect();
            if !text_ids.is_empty() {
                self.record_history();
                for id in text_ids {
                    if let Some(el) = self.scene.find_mut(id)
                        && let ElementKind::Text { font_size, .. } = &mut el.kind
                    {
                        *font_size = size_px;
                    }
                }
                self.dirty = true;
            }
        }
        cx.notify();
    }

    pub fn toggle_arrow_start(&mut self, cx: &mut Context<Self>) {
        let next = !self.active_arrow_start();
        self.arrow_start_default = next;
        let arrow_ids: Vec<u64> = self
            .selected_ids
            .iter()
            .copied()
            .filter(|id| {
                matches!(
                    self.scene.find(*id).map(|e| &e.kind),
                    Some(ElementKind::Arrow { .. })
                )
            })
            .collect();
        if !arrow_ids.is_empty() {
            self.record_history();
            for id in arrow_ids {
                if let Some(el) = self.scene.find_mut(id)
                    && let ElementKind::Arrow { arrow_start, .. } = &mut el.kind
                {
                    *arrow_start = next;
                }
            }
            self.dirty = true;
        }
        cx.notify();
    }

    pub fn active_arrow_start(&self) -> bool {
        if let Some(el) = self.selected_ids.iter().find_map(|id| {
            let el = self.scene.find(*id)?;
            matches!(el.kind, ElementKind::Arrow { .. }).then_some(el)
        }) && let ElementKind::Arrow { arrow_start, .. } = el.kind
        {
            return arrow_start;
        }
        self.arrow_start_default
    }

    pub fn active_text_font_size(&self) -> f32 {
        if let Some(edit) = &self.text_edit
            && !edit.is_frame_title
        {
            return edit.font_size;
        }
        if let Some(el) = self.selected_ids.iter().find_map(|id| {
            let el = self.scene.find(*id)?;
            matches!(el.kind, ElementKind::Text { .. }).then_some(el)
        }) && let ElementKind::Text { font_size, .. } = el.kind
        {
            return font_size;
        }
        self.text_font_size_default
    }

    pub fn has_grouped_selection(&self) -> bool {
        self.selected_ids
            .iter()
            .any(|id| self.scene.find(*id).is_some_and(|e| e.group_id.is_some()))
    }

    pub fn selection_is_locked(&self) -> bool {
        !self.selected_ids.is_empty()
            && self
                .selected_ids
                .iter()
                .all(|id| self.scene.find(*id).is_some_and(|e| e.locked))
    }

    pub fn group_selected(&mut self, cx: &mut Context<Self>) {
        if self.selected_ids.len() < 2 {
            return;
        }
        let snapshot = self.scene.elements.clone();
        if self.scene.group_elements(&self.selected_ids).is_some() {
            self.history.record(snapshot);
            self.dirty = true;
            self.show_toast("Grouped selection", false);
            cx.notify();
        }
    }

    pub fn ungroup_selected(&mut self, cx: &mut Context<Self>) {
        let snapshot = self.scene.elements.clone();
        if self.scene.ungroup_elements(&self.selected_ids) {
            self.history.record(snapshot);
            self.dirty = true;
            self.show_toast("Ungrouped", false);
            cx.notify();
        }
    }

    pub fn toggle_lock_selected(&mut self, cx: &mut Context<Self>) {
        if self.selected_ids.is_empty() {
            return;
        }
        let next = !self.selection_is_locked();
        self.record_history();
        let ids = self.selected_ids.clone();
        for id in ids {
            if let Some(el) = self.scene.find_mut(id) {
                el.locked = next;
            }
        }
        self.dirty = true;
        self.show_toast(if next { "Locked" } else { "Unlocked" }, false);
        cx.notify();
    }

    pub fn align_selected(&mut self, op: AlignOp, cx: &mut Context<Self>) {
        if self.selected_ids.len() < 2 {
            return;
        }
        let snapshot = self.scene.elements.clone();
        if self.scene.align_elements(&self.selected_ids, op) {
            self.history.record(snapshot);
            self.dirty = true;
            cx.notify();
        }
    }

    pub fn copy_as_svg(&mut self, cx: &mut Context<Self>) {
        let elements: Vec<Element> = if self.selected_ids.is_empty() {
            self.scene.elements.clone()
        } else {
            self.scene
                .elements
                .iter()
                .filter(|e| self.selected_ids.contains(&e.id))
                .cloned()
                .collect()
        };
        if elements.is_empty() {
            self.show_toast("Nothing to copy as SVG", false);
            cx.notify();
            return;
        }
        let svg = export_elements_svg(&elements, None);
        cx.write_to_clipboard(ClipboardItem::new_string(svg));
        self.show_toast("Copied SVG to clipboard", false);
        cx.notify();
    }

    pub fn zoom_to_fit(&mut self, cx: &mut Context<Self>) {
        let Some(bounds) = self.scene.content_bounds() else {
            self.reset_view(cx);
            return;
        };
        let target = Viewport::fit_rect(bounds, self.last_viewport_size, 64.0);
        self.animate_camera_to(target, 220);
        cx.notify();
    }

    pub fn zoom_to_selection(&mut self, cx: &mut Context<Self>) {
        let Some(bounds) = self.scene.selection_bounds(&self.selected_ids) else {
            self.zoom_to_fit(cx);
            return;
        };
        let target = Viewport::fit_rect(bounds, self.last_viewport_size, 80.0);
        self.animate_camera_to(target, 220);
        cx.notify();
    }

    pub fn selected_has_corners(&self) -> bool {
        matches!(self.tool, Tool::Rect | Tool::Diamond)
            || self.selected_ids.iter().any(|id| {
                self.scene.find(*id).is_some_and(|e| {
                    matches!(e.kind, ElementKind::Rect { .. } | ElementKind::Diamond { .. })
                })
            })
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.selected_ids = self.scene.elements.iter().map(|e| e.id).collect();
        self.tool = Tool::Select;
        cx.notify();
    }

    pub fn copy_selected(&mut self, cx: &mut Context<Self>) {
        if self.selected_ids.is_empty() {
            return;
        }
        let copied: Vec<Element> = self
            .scene
            .elements
            .iter()
            .filter(|e| self.selected_ids.contains(&e.id))
            .cloned()
            .collect();
        if copied.is_empty() {
            return;
        }
        let count = copied.len();
        self.internal_clipboard = copied.clone();
        self.paste_count = 0;

        if let Ok(json) = serialize_clipboard_elements(&copied) {
            cx.write_to_clipboard(ClipboardItem::new_string(json));
        }
        self.show_toast(
            if count == 1 {
                "Copied 1 item".to_string()
            } else {
                format!("Copied {count} items")
            },
            false,
        );
        cx.notify();
    }

    pub fn cut_selected(&mut self, cx: &mut Context<Self>) {
        if self.selected_ids.is_empty() {
            return;
        }
        self.copy_selected(cx);
        self.paste_count = 0;
        let ids = std::mem::take(&mut self.selected_ids);
        self.record_history();
        let count = ids.len();
        for id in ids {
            self.scene.remove(id);
        }
        self.dirty = true;
        self.show_toast(
            if count == 1 {
                "Cut 1 item".to_string()
            } else {
                format!("Cut {count} items")
            },
            false,
        );
        cx.notify();
    }

    pub fn paste_from_clipboard(&mut self, cx: &mut Context<Self>) {
        let clip_text = cx.read_from_clipboard().and_then(|item| item.text());

        // Prefer structured gpui-canvas elements from the OS clipboard.
        if let Some(raw) = &clip_text
            && let Some(elements) = parse_clipboard_elements(raw)
        {
            self.paste_elements(elements);
            cx.notify();
            return;
        }

        // If the clipboard holds non-empty plain text from another app, insert a Text element!
        if let Some(raw) = clip_text {
            let sanitized = raw.replace("\r\n", "\n").replace('\r', "\n");
            let trimmed = sanitized.trim_end();
            if !trimmed.is_empty() {
                let pos = self.scene.viewport.screen_to_world(self.last_mouse_screen);
                self.record_history();
                let id = self.scene.push_element(
                    ElementKind::Text {
                        position: pos,
                        content: trimmed.to_string(),
                        font_size: TEXT_FONT_SIZE,
                    },
                    self.style.clone(),
                );
                self.selected_ids = vec![id];
                self.tool = Tool::Select;
                self.dirty = true;
                self.show_toast("Pasted text", false);
                cx.notify();
                return;
            }
        }

        // Fallback to internal clipboard if OS clipboard was empty or unavailable.
        if !self.internal_clipboard.is_empty() {
            let elements = self.internal_clipboard.clone();
            self.paste_elements(elements);
            cx.notify();
        }
    }

    fn paste_elements(&mut self, elements: Vec<Element>) {
        self.paste_count = self.paste_count.saturating_add(1);
        let shift = PASTE_STEP * self.paste_count as f32;
        self.record_history();
        let mut group_map: HashMap<u64, u64> = HashMap::new();
        let mut new_ids = Vec::with_capacity(elements.len());
        for mut el in elements {
            el.id = self.scene.alloc_id();
            el.locked = false;
            if let Some(old_g) = el.group_id {
                let new_g = *group_map
                    .entry(old_g)
                    .or_insert_with(|| self.scene.alloc_id());
                el.group_id = Some(new_g);
            }
            el.translate(Vec2::new(shift, shift));
            new_ids.push(el.id);
            self.scene.elements.push(el);
        }
        let count = new_ids.len();
        self.selected_ids = new_ids;
        self.tool = Tool::Select;
        self.dirty = true;
        self.show_toast(
            if count == 1 {
                "Pasted 1 item".to_string()
            } else {
                format!("Pasted {count} items")
            },
            false,
        );
    }

    pub fn duplicate_selected(&mut self, cx: &mut Context<Self>) {
        if self.selected_ids.is_empty() {
            return;
        }
        let clones: Vec<Element> = self
            .scene
            .elements
            .iter()
            .filter(|e| self.selected_ids.contains(&e.id))
            .cloned()
            .collect();
        if clones.is_empty() {
            return;
        }
        self.record_history();
        let mut group_map: HashMap<u64, u64> = HashMap::new();
        let mut new_ids = Vec::with_capacity(clones.len());
        for mut el in clones {
            el.id = self.scene.alloc_id();
            el.locked = false;
            if let Some(old_g) = el.group_id {
                let new_g = *group_map
                    .entry(old_g)
                    .or_insert_with(|| self.scene.alloc_id());
                el.group_id = Some(new_g);
            }
            el.translate(Vec2::new(PASTE_STEP, PASTE_STEP));
            new_ids.push(el.id);
            self.scene.elements.push(el);
        }
        let count = new_ids.len();
        self.selected_ids = new_ids;
        self.tool = Tool::Select;
        self.dirty = true;
        self.show_toast(
            if count == 1 {
                "Duplicated 1 item".to_string()
            } else {
                format!("Duplicated {count} items")
            },
            false,
        );
        cx.notify();
    }

    pub fn bring_selected_to_front(&mut self, cx: &mut Context<Self>) {
        if self.selected_ids.is_empty() {
            return;
        }
        let snapshot = self.scene.elements.clone();
        if self.scene.bring_to_front(&self.selected_ids) {
            self.history.record(snapshot);
            self.dirty = true;
            self.show_toast("Brought to front", false);
            cx.notify();
        }
    }

    pub fn send_selected_to_back(&mut self, cx: &mut Context<Self>) {
        if self.selected_ids.is_empty() {
            return;
        }
        let snapshot = self.scene.elements.clone();
        if self.scene.send_to_back(&self.selected_ids) {
            self.history.record(snapshot);
            self.dirty = true;
            self.show_toast("Sent to back", false);
            cx.notify();
        }
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if self.text_edit.is_some() {
            self.commit_text_edit();
        }
        if let Some(prev) = self.history.undo(self.scene.elements.clone()) {
            self.scene.elements = prev;
            self.selected_ids
                .retain(|id| self.scene.find(*id).is_some());
            self.dirty = true;
            self.show_toast("Undo", false);
        }
        cx.notify();
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if self.text_edit.is_some() {
            self.commit_text_edit();
        }
        if let Some(next) = self.history.redo(self.scene.elements.clone()) {
            self.scene.elements = next;
            self.selected_ids
                .retain(|id| self.scene.find(*id).is_some());
            self.dirty = true;
            self.show_toast("Redo", false);
        }
        cx.notify();
    }

    pub fn delete_selected(&mut self, cx: &mut Context<Self>) {
        let deletable: Vec<u64> = self
            .selected_ids
            .iter()
            .copied()
            .filter(|id| self.scene.find(*id).is_some_and(|e| !e.locked))
            .collect();
        if deletable.is_empty() {
            return;
        }
        self.record_history();
        for id in &deletable {
            self.scene.remove(*id);
        }
        self.selected_ids.retain(|id| !deletable.contains(id));
        self.hovered_id = None;
        self.hovered_handle = None;
        self.dirty = true;
        cx.notify();
    }

    pub fn zoom_by(&mut self, factor: f32, anchor: Option<Vec2>, cx: &mut Context<Self>) {
        let center = anchor.unwrap_or(self.last_viewport_size.scale(0.5));
        self.scene.viewport.zoom_at(center, factor);
        cx.notify();
    }

    pub fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.scene.viewport.reset();
        cx.notify();
    }

    pub fn save_to_disk(&mut self, cx: &mut Context<Self>) {
        if self.text_edit.is_some() {
            self.commit_text_edit();
        }
        match save_scene(&self.scene, &self.file_path) {
            Ok(()) => {
                self.dirty = false;
                self.last_disk_stamp = file_stamp(&self.file_path);
                self.warned_disk_stamp = None;
                if self.menu_open {
                    self.refresh_recent_diagrams();
                }
                self.show_toast(format!("Saved {}", self.file_path.display()), false);
            }
            Err(err) => {
                self.show_toast(format!("Save failed: {err}"), true);
            }
        }
        cx.notify();
    }

    pub fn load_from_disk(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_family = "wasm")]
        {
            self.open_file_picker(cx);
            return;
        }
        #[cfg(not(target_family = "wasm"))]
        {
            self.text_edit = None;
            self.drag = None;
            if !self.file_path.exists() {
                self.show_toast(format!("No saved file at {}", self.file_path.display()), true);
                cx.notify();
                return;
            }
            match load_scene(&self.file_path) {
                Ok(scene) => {
                    self.scene = scene;
                    self.history.clear();
                    self.selected_ids.clear();
                    self.hovered_id = None;
                    self.hovered_handle = None;
                    self.dirty = false;
                    self.last_disk_stamp = file_stamp(&self.file_path);
                    self.warned_disk_stamp = None;
                    self.show_toast(format!("Loaded {}", self.file_path.display()), false);
                }
                Err(err) => {
                    self.show_toast(format!("Load failed: {err}"), true);
                }
            }
            cx.notify();
        }
    }

    pub fn export_svg(&mut self, cx: &mut Context<Self>) {
        if self.text_edit.is_some() {
            self.commit_text_edit();
        }
        let svg_path = default_svg_path(&self.file_path);
        match export_svg_to_file(&self.scene, &svg_path, self.theme().bg_hex) {
            Ok(()) => {
                self.show_toast(format!("Exported {}", svg_path.display()), false);
            }
            Err(err) => {
                self.show_toast(format!("SVG export failed: {err}"), true);
            }
        }
        cx.notify();
    }

    pub fn export_pdf(&mut self, cx: &mut Context<Self>) {
        if self.text_edit.is_some() {
            self.commit_text_edit();
        }
        let pdf_path = default_pdf_path(&self.file_path);
        let scene = self.scene.clone();
        let theme = self.theme();
        let dark = theme.dark;
        let bg_hex = theme.bg_hex;
        let has_slides = scene
            .elements
            .iter()
            .any(|e| matches!(e.kind, ElementKind::Frame { .. }));

        #[cfg(target_family = "wasm")]
        {
            match export_pdf_to_file(&scene, &pdf_path, dark, bg_hex) {
                Ok(pages) => {
                    let msg = if has_slides {
                        let label = if pages == 1 { "slide" } else { "slides" };
                        format!("Opened print preview for {pages} {label} — choose Save as PDF")
                    } else {
                        "Opened print preview — choose Save as PDF".to_string()
                    };
                    self.show_toast(msg, false);
                }
                Err(err) => {
                    self.show_toast(format!("PDF export failed: {err}"), true);
                }
            }
            cx.notify();
        }

        #[cfg(not(target_family = "wasm"))]
        {
            self.show_toast(
                if has_slides {
                    "Exporting slides to PDF..."
                } else {
                    "Exporting PDF..."
                },
                false,
            );
            cx.notify();

            let out_path = pdf_path.clone();
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move { export_pdf_to_file(&scene, &out_path, dark, bg_hex) })
                    .await;
                let _ = this.update(cx, |app, cx| {
                    match result {
                        Ok(pages) => {
                            let msg = if has_slides {
                                let label = if pages == 1 { "slide" } else { "slides" };
                                format!("Exported {pages} {label} to {}", pdf_path.display())
                            } else {
                                format!("Exported {}", pdf_path.display())
                            };
                            app.show_toast(msg, false);
                        }
                        Err(err) => {
                            app.show_toast(format!("PDF export failed: {err}"), true);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    pub fn selected_is_arrow(&self) -> bool {
        self.selected_ids.iter().any(|id| {
            self.scene
                .find(*id)
                .is_some_and(|el| matches!(el.kind, ElementKind::Arrow { .. }))
        })
    }

    pub fn active_arrowhead(&self) -> bool {
        if let Some(el) = self.selected_ids.iter().find_map(|id| {
            let el = self.scene.find(*id)?;
            matches!(el.kind, ElementKind::Arrow { .. }).then_some(el)
        }) && let ElementKind::Arrow { arrowhead, .. } = el.kind
        {
            return arrowhead;
        }
        self.arrowhead_default
    }

    fn record_history(&mut self) {
        self.history.record(self.scene.elements.clone());
    }

    fn commit_text_edit(&mut self) {
        let Some(edit) = self.text_edit.take() else {
            return;
        };
        if edit.is_frame_title {
            if let Some(id) = edit.editing_id {
                self.record_history();
                if let Some(el) = self.scene.find_mut(id)
                    && let ElementKind::Frame { title, .. } = &mut el.kind
                {
                    *title = edit.content.trim().to_string();
                }
                self.dirty = true;
            }
            return;
        }
        let trimmed = edit.content.trim_end();
        if let Some(id) = edit.editing_id {
            self.record_history();
            if trimmed.is_empty() {
                self.scene.remove(id);
                self.selected_ids.retain(|s| *s != id);
            } else if let Some(el) = self.scene.find_mut(id) {
                el.kind = ElementKind::Text {
                    position: edit.position,
                    content: trimmed.to_string(),
                    font_size: edit.font_size,
                };
                el.style = edit.style;
            }
            self.dirty = true;
        } else if !trimmed.is_empty() {
            self.record_history();
            let id = self.scene.push_element(
                ElementKind::Text {
                    position: edit.position,
                    content: trimmed.to_string(),
                    font_size: edit.font_size,
                },
                edit.style,
            );
            self.selected_ids = vec![id];
            if !self.tool_locked {
                self.tool = Tool::Select;
            }
            self.dirty = true;
        }
    }

    fn begin_text_edit_existing(&mut self, id: u64) -> bool {
        let Some(el) = self.scene.find(id).cloned() else {
            return false;
        };
        if let ElementKind::Text {
            position,
            content,
            font_size,
        } = el.kind
        {
            self.selected_ids = vec![id];
            self.text_edit = Some(TextEditState {
                editing_id: Some(id),
                position,
                content,
                marked_range: None,
                font_size,
                style: el.style,
                is_frame_title: false,
            });
            true
        } else if let ElementKind::Frame { rect, title } = el.kind {
            let r = rect.normalized();
            self.selected_ids = vec![id];
            self.text_edit = Some(TextEditState {
                editing_id: Some(id),
                position: Vec2::new(r.left() + 2.0, r.top() - 26.0),
                content: title,
                marked_range: None,
                font_size: 14.0,
                style: Style {
                    font_family: FontFamily::Sans,
                    ..el.style
                },
                is_frame_title: true,
            });
            true
        } else {
            false
        }
    }

    fn current_draft(&self) -> Option<Element> {
        let drag = self.drag.as_ref()?;
        let kind = match drag {
            DragAction::DrawRect { start, current } => ElementKind::Rect {
                rect: Rect::from_points(*start, *current),
            },
            DragAction::DrawDiamond { start, current } => ElementKind::Diamond {
                rect: Rect::from_points(*start, *current),
            },
            DragAction::DrawEllipse { start, current } => ElementKind::Ellipse {
                rect: Rect::from_points(*start, *current),
            },
            DragAction::DrawFreehand { points } => ElementKind::Freehand {
                points: points.clone(),
            },
            DragAction::DrawArrow { start, current } => ElementKind::Arrow {
                start: *start,
                end: *current,
                arrow_start: self.arrow_start_default,
                arrowhead: self.arrowhead_default,
            },
            DragAction::DrawFrame { start, current } => ElementKind::Frame {
                rect: Rect::from_points(*start, *current),
                title: self.scene.next_slide_title(),
            },
            _ => return None,
        };
        Some(Element {
            id: 0,
            kind,
            style: self.style.clone(),
            group_id: None,
            locked: false,
        })
    }

    fn current_marquee(&self) -> Option<Rect> {
        match &self.drag {
            Some(DragAction::Marquee { start, current, .. }) => {
                Some(Rect::from_points(*start, *current))
            }
            _ => None,
        }
    }

    fn nudge_selected(&mut self, dx: f32, dy: f32, cx: &mut Context<Self>) {
        if self.selected_ids.is_empty() {
            return;
        }
        self.record_history();
        let ids = self.selected_ids.clone();
        for id in ids {
            if let Some(el) = self.scene.find_mut(id) {
                el.translate(Vec2::new(dx, dy));
            }
        }
        self.dirty = true;
        cx.notify();
    }

    fn hit_test_single_selection_handle(&self, world: Vec2) -> Option<(u64, Handle)> {
        if self.selected_ids.len() != 1 {
            return None;
        }
        let id = self.selected_ids[0];
        let el = self.scene.find(id)?;
        if el.locked {
            return None;
        }
        let pad = selection_pad_world(self.scene.viewport);
        let tol = 10.0 / self.scene.viewport.zoom.max(0.25);
        let handle = hit_test_handles(el, world, pad, tol)?;
        Some((id, handle))
    }

    fn on_pointer_down(
        &mut self,
        button: MouseButton,
        ev: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_handle.focus(window, cx);
        let screen = Vec2::new(f32::from(ev.position.x), f32::from(ev.position.y));
        self.last_mouse_screen = screen;
        let world = self.scene.viewport.screen_to_world(screen);
        let shift = ev.modifiers.shift;

        if button == MouseButton::Middle || (button == MouseButton::Left && self.space_held) {
            self.drag = Some(DragAction::Pan { last_screen: screen });
            cx.notify();
            return;
        }
        if button != MouseButton::Left {
            return;
        }

        if self.is_presenting() {
            return;
        }

        if self.help_open {
            self.help_open = false;
            cx.notify();
            return;
        }

        if self.menu_open {
            self.menu_open = false;
            cx.notify();
            return;
        }

        if self.text_edit.is_some() {
            self.commit_text_edit();
            if self.tool != Tool::Text {
                cx.notify();
                return;
            }
        }

        match self.tool {
            Tool::Hand => {
                self.drag = Some(DragAction::Pan { last_screen: screen });
            }
            Tool::Eraser => {
                let tol = 12.0 / self.scene.viewport.zoom.max(0.25);
                let mut marked = Vec::new();
                if let Some(id) = hit_test_scene(&self.scene, world, tol)
                    && self.scene.find(id).is_some_and(|e| !e.locked)
                {
                    marked.push(id);
                }
                self.drag = Some(DragAction::Erase {
                    marked_ids: marked,
                    trail: vec![world],
                });
            }
            Tool::Select => {
                // 1) Check resize / endpoint handles on single selected element first.
                if !shift && let Some((id, handle)) = self.hit_test_single_selection_handle(world)
                    && let Some(orig) = self.scene.find(id).cloned()
                {
                    let orig_bounds = orig.bounds();
                    self.drag = Some(DragAction::ResizeElement {
                        id,
                        handle,
                        original: orig,
                        original_bounds: orig_bounds,
                        pre_drag_snapshot: self.scene.elements.clone(),
                        changed: false,
                    });
                    cx.notify();
                    return;
                }

                let tol = 8.0 / self.scene.viewport.zoom.max(0.25);
                let hit = hit_test_scene(&self.scene, world, tol);

                // Double-click detection (text edit or Excalidraw-style double-click to add text).
                let now = Instant::now();
                let is_double = self.last_click.is_some_and(|(t, p, prev_id)| {
                    now.duration_since(t) <= DOUBLE_CLICK_WINDOW
                        && p.distance(screen) <= DOUBLE_CLICK_MAX_DIST_PX
                        && prev_id == hit
                });
                self.last_click = Some((now, screen, hit));

                if is_double {
                    if let Some(id) = hit {
                        if self.begin_text_edit_existing(id) {
                            cx.notify();
                            return;
                        }
                        // Excalidraw-style double-click inside Rect/Diamond/Ellipse creates centered label!
                        if let Some(el) = self.scene.find(id)
                            && matches!(
                                el.kind,
                                ElementKind::Rect { .. }
                                    | ElementKind::Diamond { .. }
                                    | ElementKind::Ellipse { .. }
                            )
                        {
                            let c = el.bounds().center();
                            let style = el.style.clone();
                            self.selected_ids.clear();
                            self.text_edit = Some(TextEditState {
                                editing_id: None,
                                position: Vec2::new(c.x - 40.0, c.y - self.text_font_size_default * 0.65),
                                content: String::new(),
                                marked_range: None,
                                font_size: self.text_font_size_default,
                                style,
                                is_frame_title: false,
                            });
                            cx.notify();
                            return;
                        }
                    } else {
                        self.selected_ids.clear();
                        self.text_edit = Some(TextEditState {
                            editing_id: None,
                            position: world,
                            content: String::new(),
                            marked_range: None,
                            font_size: self.text_font_size_default,
                            style: self.style.clone(),
                            is_frame_title: false,
                        });
                        cx.notify();
                        return;
                    }
                }

                if let Some(id) = hit {
                    let group_members = self.scene.expand_with_groups(&[id]);
                    if shift {
                        let all_selected = group_members.iter().all(|m| self.selected_ids.contains(m));
                        if all_selected {
                            self.selected_ids.retain(|s| !group_members.contains(s));
                        } else {
                            for m in group_members {
                                if !self.selected_ids.contains(&m) {
                                    self.selected_ids.push(m);
                                }
                            }
                        }
                    } else if !self.selected_ids.contains(&id) {
                        self.selected_ids = group_members;
                    }

                    if self.selected_ids.len() == 1
                        && let Some(el) = self.scene.find(self.selected_ids[0])
                    {
                        self.style = el.style.clone();
                    }

                    let movable: Vec<u64> = self
                        .selected_ids
                        .iter()
                        .copied()
                        .filter(|mid| self.scene.find(*mid).is_some_and(|e| !e.locked))
                        .collect();
                    if self.selected_ids.contains(&id) && !movable.is_empty() {
                        let bounds = self
                            .scene
                            .selection_bounds(&movable)
                            .unwrap_or_default();
                        self.drag = Some(DragAction::MoveSelection {
                            ids: movable,
                            last_world: world,
                            moved: false,
                            pre_drag_snapshot: self.scene.elements.clone(),
                            unsnapped_bounds: bounds,
                            snap_offset: Vec2::ZERO,
                        });
                    }
                } else {
                    // Empty canvas drag starts marquee box selection.
                    let base = if shift {
                        self.selected_ids.clone()
                    } else {
                        self.selected_ids.clear();
                        Vec::new()
                    };
                    self.drag = Some(DragAction::Marquee {
                        start: world,
                        current: world,
                        additive: shift,
                        base_selection: base,
                    });
                }
            }
            Tool::Rect => {
                self.selected_ids.clear();
                self.drag = Some(DragAction::DrawRect {
                    start: world,
                    current: world,
                });
            }
            Tool::Diamond => {
                self.selected_ids.clear();
                self.drag = Some(DragAction::DrawDiamond {
                    start: world,
                    current: world,
                });
            }
            Tool::Ellipse => {
                self.selected_ids.clear();
                self.drag = Some(DragAction::DrawEllipse {
                    start: world,
                    current: world,
                });
            }
            Tool::Freehand => {
                self.selected_ids.clear();
                self.drag = Some(DragAction::DrawFreehand {
                    points: vec![world],
                });
            }
            Tool::Arrow => {
                self.selected_ids.clear();
                self.drag = Some(DragAction::DrawArrow {
                    start: world,
                    current: world,
                });
            }
            Tool::Text => {
                self.selected_ids.clear();
                self.text_edit = Some(TextEditState {
                    editing_id: None,
                    position: world,
                    content: String::new(),
                    marked_range: None,
                    font_size: self.text_font_size_default,
                    style: self.style.clone(),
                    is_frame_title: false,
                });
            }
            Tool::Frame => {
                self.selected_ids.clear();
                self.drag = Some(DragAction::DrawFrame {
                    start: world,
                    current: world,
                });
            }
        }
        cx.notify();
    }

    fn on_pointer_move(&mut self, ev: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.is_presenting() {
            return;
        }
        let screen = Vec2::new(f32::from(ev.position.x), f32::from(ev.position.y));
        self.last_mouse_screen = screen;
        let world = self.scene.viewport.screen_to_world(screen);
        let shift = ev.modifiers.shift;
        let zoom = self.scene.viewport.zoom;

        // When idle in Select mode, update hover element and handle for tactile feedback.
        if self.drag.is_none() {
            if self.tool == Tool::Select && !self.space_held {
                let next_handle = self.hit_test_single_selection_handle(world).map(|(_, h)| h);
                let next_hover = if next_handle.is_some() {
                    None
                } else {
                    let tol = 8.0 / zoom.max(0.25);
                    hit_test_scene(&self.scene, world, tol)
                };
                if next_handle != self.hovered_handle || next_hover != self.hovered_id {
                    self.hovered_handle = next_handle;
                    self.hovered_id = next_hover;
                    cx.notify();
                }
            } else if self.hovered_id.is_some() || self.hovered_handle.is_some() {
                self.hovered_id = None;
                self.hovered_handle = None;
                cx.notify();
            }
            return;
        }

        let button_held = matches!(
            ev.pressed_button,
            Some(MouseButton::Left | MouseButton::Middle)
        );
        if !button_held {
            self.finish_drag();
            cx.notify();
            return;
        }

        match self.drag.as_mut() {
            Some(DragAction::Pan { last_screen }) => {
                let delta = screen.sub(*last_screen);
                self.scene.viewport.pan_by(delta);
                *last_screen = screen;
            }
            Some(DragAction::MoveSelection {
                ids,
                last_world,
                moved,
                unsnapped_bounds,
                snap_offset,
                ..
            }) => {
                let raw_delta = world.sub(*last_world);
                if raw_delta.length() > 1e-4 {
                    unsnapped_bounds.x += raw_delta.x;
                    unsnapped_bounds.y += raw_delta.y;
                    let (new_snap, guides) = if shift {
                        (Vec2::ZERO, Vec::new())
                    } else {
                        let threshold = 6.0 / zoom.max(0.25);
                        compute_snap(&self.scene, ids, *unsnapped_bounds, threshold)
                    };
                    let apply_delta = raw_delta.add(new_snap).sub(*snap_offset);
                    *snap_offset = new_snap;
                    self.snap_guides = guides;
                    for id in ids.iter() {
                        if let Some(el) = self.scene.find_mut(*id) {
                            el.translate(apply_delta);
                        }
                    }
                    *last_world = world;
                    *moved = true;
                }
            }
            Some(DragAction::ResizeElement {
                id,
                handle,
                original,
                original_bounds,
                changed,
                ..
            }) => {
                if let Some(el) = self.scene.find_mut(*id) {
                    match handle {
                        Handle::ArrowStart => {
                            if let ElementKind::Arrow { start, end, .. } = &mut el.kind {
                                *start = if shift {
                                    snap_angle_45(*end, world)
                                } else {
                                    world
                                };
                                *changed = true;
                            }
                        }
                        Handle::ArrowEnd => {
                            if let ElementKind::Arrow { start, end, .. } = &mut el.kind {
                                *end = if shift {
                                    snap_angle_45(*start, world)
                                } else {
                                    world
                                };
                                *changed = true;
                            }
                        }
                        _ => {
                            let next_bounds =
                                apply_resize_handle(*original_bounds, *handle, world, shift);
                            el.scale_from_bounds(original, *original_bounds, next_bounds);
                            *changed = true;
                        }
                    }
                }
            }
            Some(DragAction::Marquee {
                start,
                current,
                additive,
                base_selection,
            }) => {
                *current = world;
                let hits = hit_test_marquee(&self.scene, Rect::from_points(*start, *current));
                if *additive {
                    let mut merged = base_selection.clone();
                    for id in hits {
                        if !merged.contains(&id) {
                            merged.push(id);
                        }
                    }
                    self.selected_ids = merged;
                } else {
                    self.selected_ids = hits;
                }
            }
            Some(DragAction::DrawRect { start, current })
            | Some(DragAction::DrawDiamond { start, current })
            | Some(DragAction::DrawEllipse { start, current }) => {
                *current = if shift {
                    constrain_square(*start, world)
                } else {
                    world
                };
            }
            Some(DragAction::Erase { marked_ids, trail }) => {
                let tol = 12.0 / zoom.max(0.25);
                if let Some(id) = hit_test_scene(&self.scene, world, tol)
                    && self.scene.find(id).is_some_and(|e| !e.locked)
                    && !marked_ids.contains(&id)
                {
                    marked_ids.push(id);
                }
                if trail
                    .last()
                    .is_none_or(|p| p.distance(world) >= 2.0 / zoom.max(0.25))
                {
                    trail.push(world);
                    if trail.len() > 28 {
                        trail.remove(0);
                    }
                }
            }
            Some(DragAction::DrawFreehand { points }) => {
                let min_world_dist = FREEHAND_MIN_DIST_PX / zoom.max(0.25);
                if points
                    .last()
                    .is_none_or(|p| p.distance(world) >= min_world_dist)
                {
                    points.push(world);
                }
            }
            Some(DragAction::DrawArrow { start, current }) => {
                *current = if shift {
                    snap_angle_45(*start, world)
                } else {
                    world
                };
            }
            Some(DragAction::DrawFrame { start, current }) => {
                if shift {
                    let dx = world.x - start.x;
                    let w = dx.abs().max(20.0);
                    let h = w * 9.0 / 16.0;
                    *current = Vec2::new(
                        start.x + if dx >= 0.0 { w } else { -w },
                        start.y + if world.y >= start.y { h } else { -h },
                    );
                } else {
                    *current = world;
                }
            }
            None => {}
        }
        cx.notify();
    }

    fn finish_drag(&mut self) {
        self.snap_guides.clear();
        let Some(drag) = self.drag.take() else {
            return;
        };
        match drag {
            DragAction::Pan { .. } | DragAction::Marquee { .. } => {}
            DragAction::Erase { marked_ids, .. } => {
                if !marked_ids.is_empty() {
                    self.record_history();
                    for id in &marked_ids {
                        self.scene.remove(*id);
                    }
                    self.selected_ids.retain(|id| !marked_ids.contains(id));
                    self.hovered_id = None;
                    self.hovered_handle = None;
                    self.dirty = true;
                }
            }
            DragAction::MoveSelection {
                moved,
                pre_drag_snapshot,
                ..
            } => {
                if moved {
                    self.history.record(pre_drag_snapshot);
                    self.dirty = true;
                }
            }
            DragAction::ResizeElement {
                changed,
                pre_drag_snapshot,
                ..
            } => {
                if changed {
                    self.history.record(pre_drag_snapshot);
                    self.dirty = true;
                }
            }
            DragAction::DrawRect { start, current } => {
                let r = Rect::from_points(start, current);
                if r.w >= 3.0 || r.h >= 3.0 {
                    self.record_history();
                    let id = self
                        .scene
                        .push_element(ElementKind::Rect { rect: r }, self.style.clone());
                    self.selected_ids = vec![id];
                    if !self.tool_locked {
                        self.tool = Tool::Select;
                    }
                    self.dirty = true;
                }
            }
            DragAction::DrawDiamond { start, current } => {
                let r = Rect::from_points(start, current);
                if r.w >= 3.0 || r.h >= 3.0 {
                    self.record_history();
                    let id = self
                        .scene
                        .push_element(ElementKind::Diamond { rect: r }, self.style.clone());
                    self.selected_ids = vec![id];
                    if !self.tool_locked {
                        self.tool = Tool::Select;
                    }
                    self.dirty = true;
                }
            }
            DragAction::DrawEllipse { start, current } => {
                let r = Rect::from_points(start, current);
                if r.w >= 3.0 || r.h >= 3.0 {
                    self.record_history();
                    let id = self
                        .scene
                        .push_element(ElementKind::Ellipse { rect: r }, self.style.clone());
                    self.selected_ids = vec![id];
                    if !self.tool_locked {
                        self.tool = Tool::Select;
                    }
                    self.dirty = true;
                }
            }
            DragAction::DrawFreehand { points } => {
                if !points.is_empty() {
                    self.record_history();
                    let id = self
                        .scene
                        .push_element(ElementKind::Freehand { points }, self.style.clone());
                    self.selected_ids = vec![id];
                    self.dirty = true;
                }
            }
            DragAction::DrawArrow { start, current } => {
                if start.distance(current) >= 4.0 {
                    self.record_history();
                    let id = self.scene.push_element(
                        ElementKind::Arrow {
                            start,
                            end: current,
                            arrow_start: self.arrow_start_default,
                            arrowhead: self.arrowhead_default,
                        },
                        self.style.clone(),
                    );
                    self.selected_ids = vec![id];
                    if !self.tool_locked {
                        self.tool = Tool::Select;
                    }
                    self.dirty = true;
                }
            }
            DragAction::DrawFrame { start, current } => {
                let r = Rect::from_points(start, current);
                let frame_rect = if r.w < 24.0 && r.h < 24.0 {
                    // Single click drops a standard 16:9 slide frame centered on cursor.
                    Rect {
                        x: start.x - 480.0,
                        y: start.y - 270.0,
                        w: 960.0,
                        h: 540.0,
                    }
                } else {
                    r
                };
                self.record_history();
                let title = self.scene.next_slide_title();
                let id = self.scene.push_element(
                    ElementKind::Frame {
                        rect: frame_rect,
                        title,
                    },
                    Style {
                        font_family: FontFamily::Sans,
                        ..self.style.clone()
                    },
                );
                self.selected_ids = vec![id];
                if !self.tool_locked {
                    self.tool = Tool::Select;
                }
                self.dirty = true;
            }
        }
    }

    fn on_scroll(&mut self, ev: &ScrollEvent, cx: &mut Context<Self>) {
        if self.is_presenting() {
            return;
        }
        let delta = ev.delta.pixel_delta(px(24.0));
        let dx = f32::from(delta.x);
        let dy = f32::from(delta.y);

        if ev.modifiers.control || ev.modifiers.platform {
            let anchor = Vec2::new(f32::from(ev.position.x), f32::from(ev.position.y));
            let factor = (dy * 0.0045).exp().clamp(0.7, 1.45);
            self.scene.viewport.zoom_at(anchor, factor);
        } else {
            self.scene.viewport.pan_by(Vec2::new(dx, dy));
        }
        cx.notify();
    }

    fn on_pinch(&mut self, ev: &PinchEvent, cx: &mut Context<Self>) {
        if self.is_presenting() {
            return;
        }
        if ev.phase == TouchPhase::Started {
            self.drag = None;
        }
        let anchor = Vec2::new(f32::from(ev.position.x), f32::from(ev.position.y));
        let factor = (1.0 + ev.delta).clamp(0.5, 2.0);
        self.scene.viewport.zoom_at(anchor, factor);
        cx.notify();
    }

    fn on_touch_drag(
        &mut self,
        ev: &TouchDragEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_presenting() {
            match ev.phase {
                TouchPhase::Started => {
                    window.prevent_default();
                }
                TouchPhase::Ended => {
                    let dx = f32::from(ev.position.x - ev.start_position.x);
                    let dy = f32::from(ev.position.y - ev.start_position.y);
                    if dx.abs() > 48.0 && dx.abs() > dy.abs() * 1.35 {
                        if dx < 0.0 {
                            self.present_next(cx);
                        } else {
                            self.present_prev(cx);
                        }
                    }
                }
                _ => {}
            }
            return;
        }

        if self.menu_open || self.help_open || self.is_editing_text() {
            return;
        }

        match ev.phase {
            TouchPhase::Started => {
                // Hand pans via GPUI's native scroll+momentum; Text taps open the virtual keyboard.
                if matches!(self.tool, Tool::Hand | Tool::Text) {
                    return;
                }
                let start_screen =
                    Vec2::new(f32::from(ev.start_position.x), f32::from(ev.start_position.y));
                let world = self.scene.viewport.screen_to_world(start_screen);
                if self.tool == Tool::Select {
                    let tol = 14.0 / self.scene.viewport.zoom.max(0.25);
                    let on_handle = self.hit_test_single_selection_handle(world).is_some();
                    let hit_id = hit_test_scene(&self.scene, world, tol);
                    let hit_text = hit_id.is_some_and(|id| {
                        self.scene
                            .find(id)
                            .is_some_and(|e| matches!(e.kind, ElementKind::Text { .. }))
                    });
                    if (!on_handle && hit_id.is_none()) || hit_text {
                        // Empty canvas pans smoothly with 1 finger; text taps let GPUI deliver
                        // real taps/double-taps without blocking virtual keyboard summoning.
                        return;
                    }
                }
                window.prevent_default();
                let down = MouseDownEvent {
                    button: MouseButton::Left,
                    position: ev.start_position,
                    modifiers: Modifiers::none(),
                    click_count: 1,
                    first_mouse: false,
                };
                self.on_pointer_down(MouseButton::Left, &down, window, cx);
            }
            TouchPhase::Moved => {
                if self.drag.is_some() {
                    let mv = MouseMoveEvent {
                        position: ev.position,
                        pressed_button: Some(MouseButton::Left),
                        modifiers: Modifiers::none(),
                    };
                    self.on_pointer_move(&mv, cx);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if self.drag.is_some() {
                    self.finish_drag();
                    cx.notify();
                }
            }
        }
    }

    fn on_key_down(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = ev.keystroke.key.as_str();
        let ctrl = ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;
        let shift = ev.keystroke.modifiers.shift;
        let alt = ev.keystroke.modifiers.alt;

        // Presentation mode owns keyboard navigation.
        if self.is_presenting() {
            if ctrl && shift && key == "e" {
                cx.stop_propagation();
                self.export_pdf(cx);
                return;
            }
            match key {
                "escape" => self.exit_presentation(cx),
                "right" | "down" | "space" | "enter" | "pagedown" => self.present_next(cx),
                "left" | "up" | "backspace" | "pageup" => self.present_prev(cx),
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                    if let Ok(n) = key.parse::<usize>() {
                        self.present_goto(n - 1, cx);
                    }
                }
                _ => {}
            }
            return;
        }

        // Inline text editing mode captures typing keys and text clipboard shortcuts.
        if let Some(edit) = &mut self.text_edit {
            if ctrl {
                match key {
                    "c" => {
                        cx.write_to_clipboard(ClipboardItem::new_string(edit.content.clone()));
                        return;
                    }
                    "x" => {
                        cx.write_to_clipboard(ClipboardItem::new_string(edit.content.clone()));
                        edit.content.clear();
                        cx.notify();
                        return;
                    }
                    "v" => {
                        if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                            let clean = text.replace("\r\n", "\n").replace('\r', "\n");
                            edit.content.push_str(&clean);
                            cx.notify();
                        }
                        return;
                    }
                    "enter" => {
                        self.commit_text_edit();
                        cx.notify();
                        return;
                    }
                    _ => return,
                }
            }
            if key == "escape" {
                cx.stop_propagation();
                self.commit_text_edit();
                cx.notify();
                return;
            }
            if key == "enter" {
                cx.stop_propagation();
                if edit.is_frame_title {
                    self.commit_text_edit();
                } else {
                    edit.content.push('\n');
                }
                cx.notify();
                return;
            }
            if key == "backspace" {
                cx.stop_propagation();
                edit.marked_range = None;
                edit.content.pop();
                cx.notify();
                return;
            }
            #[cfg(target_family = "wasm")]
            {
                // On web, printable text (including space, IME, autocorrect, emoji, and mobile
                // virtual keyboards) flows through `EntityInputHandler::replace_text_in_range`.
                return;
            }
            #[cfg(not(target_family = "wasm"))]
            {
                if key == "space" {
                    edit.content.push(' ');
                    cx.notify();
                    return;
                }
                if !alt {
                    if let Some(ch) = &ev.keystroke.key_char {
                        if !ch.chars().any(|c| c.is_control()) {
                            edit.content.push_str(ch);
                            cx.notify();
                        }
                    } else if key.chars().count() == 1 {
                        let s = if shift {
                            key.to_uppercase()
                        } else {
                            key.to_string()
                        };
                        edit.content.push_str(&s);
                        cx.notify();
                    }
                    return;
                }
            }
        }

        if key == "space" && !ctrl && !alt {
            self.space_held = true;
            cx.notify();
            return;
        }

        // Ctrl/Cmd shortcuts
        if ctrl {
            let mut handled = true;
            match key {
                "c" if shift => self.copy_as_svg(cx),
                "c" => self.copy_selected(cx),
                "x" => self.cut_selected(cx),
                "v" => self.paste_from_clipboard(cx),
                "d" => self.duplicate_selected(cx),
                "a" => self.select_all(cx),
                "g" if shift => self.ungroup_selected(cx),
                "g" => self.group_selected(cx),
                "l" if shift => self.toggle_lock_selected(cx),
                "'" | "apostrophe" => self.toggle_grid(cx),
                "z" if shift => self.redo(cx),
                "z" => self.undo(cx),
                "y" => self.redo(cx),
                "s" => self.save_to_disk(cx),
                "o" => self.load_from_disk(cx),
                "e" if shift => self.export_pdf(cx),
                "e" => self.export_svg(cx),
                "p" if shift => self.start_presentation(cx),
                "=" | "+" => self.zoom_by(1.2, None, cx),
                "-" | "_" => self.zoom_by(1.0 / 1.2, None, cx),
                "0" => self.reset_view(cx),
                _ => handled = false,
            }
            if handled {
                cx.stop_propagation();
            }
            return;
        }

        if alt {
            return;
        }

        let nudge = if shift { 10.0 } else { 1.0 };
        if shift && (key == "!" || key == "1") {
            self.zoom_to_fit(cx);
            return;
        }
        if shift && (key == "@" || key == "2") {
            self.zoom_to_selection(cx);
            return;
        }
        if key == "?" || (shift && key == "/") {
            self.toggle_help(cx);
            return;
        }
        match key {
            "h" => self.set_tool(Tool::Hand, cx),
            "v" | "1" => self.set_tool(Tool::Select, cx),
            "r" | "2" => self.set_tool(Tool::Rect, cx),
            "d" | "3" => self.set_tool(Tool::Diamond, cx),
            "e" | "4" => self.set_tool(Tool::Ellipse, cx),
            "a" | "5" => self.set_tool(Tool::Arrow, cx),
            "p" | "6" => self.set_tool(Tool::Freehand, cx),
            "t" | "7" => self.set_tool(Tool::Text, cx),
            "f" | "8" => self.set_tool(Tool::Frame, cx),
            "x" | "9" => self.set_tool(Tool::Eraser, cx),
            "q" | "l" => self.toggle_tool_lock(cx),
            "]" => self.bring_selected_to_front(cx),
            "[" => self.send_selected_to_back(cx),
            "escape" => {
                if self.help_open {
                    self.help_open = false;
                } else if self.menu_open {
                    self.menu_open = false;
                } else if self.drag.is_some() {
                    self.drag = None;
                } else {
                    self.selected_ids.clear();
                    self.tool = Tool::Select;
                }
                cx.notify();
            }
            "delete" | "backspace" => self.delete_selected(cx),
            "enter" => {
                if self.selected_ids.len() == 1
                    && self.begin_text_edit_existing(self.selected_ids[0])
                {
                    cx.notify();
                }
            }
            "left" => self.nudge_selected(-nudge, 0.0, cx),
            "right" => self.nudge_selected(nudge, 0.0, cx),
            "up" => self.nudge_selected(0.0, -nudge, cx),
            "down" => self.nudge_selected(0.0, nudge, cx),
            "+" | "=" => self.zoom_by(1.2, None, cx),
            "-" | "_" => self.zoom_by(1.0 / 1.2, None, cx),
            "0" => self.reset_view(cx),
            _ => {}
        }
    }

    fn on_key_up(&mut self, ev: &KeyUpEvent, cx: &mut Context<Self>) {
        if ev.keystroke.key == "space" {
            self.space_held = false;
            cx.notify();
        }
    }

    fn handle_cursor(handle: Handle) -> CursorStyle {
        match handle {
            Handle::TopLeft | Handle::BottomRight => CursorStyle::ResizeUpRightDownLeft,
            Handle::TopRight | Handle::BottomLeft => CursorStyle::ResizeUpLeftDownRight,
            Handle::Left | Handle::Right => CursorStyle::ResizeLeftRight,
            Handle::Top | Handle::Bottom => CursorStyle::ResizeUpDown,
            Handle::ArrowStart | Handle::ArrowEnd => CursorStyle::Crosshair,
        }
    }

    fn current_cursor(&self) -> CursorStyle {
        if matches!(self.drag, Some(DragAction::Pan { .. })) {
            return CursorStyle::ClosedHand;
        }
        if let Some(DragAction::ResizeElement { handle, .. }) = self.drag {
            return Self::handle_cursor(handle);
        }
        if self.space_held {
            return CursorStyle::OpenHand;
        }
        match self.tool {
            Tool::Hand => CursorStyle::OpenHand,
            Tool::Eraser => CursorStyle::Crosshair,
            Tool::Select => {
                if matches!(self.drag, Some(DragAction::MoveSelection { .. })) {
                    CursorStyle::ClosedHand
                } else if let Some(h) = self.hovered_handle {
                    Self::handle_cursor(h)
                } else {
                    CursorStyle::Arrow
                }
            }
            Tool::Text => CursorStyle::IBeam,
            Tool::Rect
            | Tool::Diamond
            | Tool::Ellipse
            | Tool::Freehand
            | Tool::Arrow
            | Tool::Frame => CursorStyle::Crosshair,
        }
    }
}

pub fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("scene.gcanvas")
        .to_string()
}

impl Render for CanvasApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let win_size = window.bounds().size;
        self.last_viewport_size = Vec2::new(f32::from(win_size.width), f32::from(win_size.height));

        // Advance smooth slide transition animation if active.
        if let Some(anim) = &self.camera_anim {
            let progress = anim.started_at.elapsed().as_secs_f32()
                / anim.duration.as_secs_f32().max(0.001);
            if progress >= 1.0 {
                self.scene.viewport = anim.to;
                self.camera_anim = None;
            } else {
                let eased = 1.0 - (1.0 - progress).powi(3);
                self.scene.viewport = anim.from.lerp(anim.to, eased);
                window.request_animation_frame();
            }
        }

        let (erasing_ids, eraser_trail) = match &self.drag {
            Some(DragAction::Erase { marked_ids, trail }) => (marked_ids.clone(), trail.clone()),
            _ => (Vec::new(), Vec::new()),
        };

        let presenting = self.is_presenting();
        let theme = self.theme();
        let vp = self.scene.viewport;
        let pad_world = 80.0 / vp.zoom.max(0.15);
        let world_tl = vp.screen_to_world(Vec2::ZERO);
        let world_br = vp.screen_to_world(self.last_viewport_size);
        let visible_world = Rect::from_points(world_tl, world_br).expand(pad_world);
        let visible_elements: Vec<Element> = self
            .scene
            .elements
            .iter()
            .filter(|el| {
                el.bounds().intersects(visible_world)
                    || self.selected_ids.contains(&el.id)
                    || self.hovered_id == Some(el.id)
            })
            .cloned()
            .collect();
        let snapshot = RenderSnapshot {
            viewport: vp,
            elements: visible_elements,
            selected_ids: self.selected_ids.clone(),
            hovered_id: self.hovered_id,
            erasing_ids,
            eraser_trail,
            snap_guides: self.snap_guides.clone(),
            marquee: self.current_marquee(),
            draft: self.current_draft(),
            active_text: self.text_edit.as_ref().map(|t| ActiveTextRender {
                editing_id: if t.is_frame_title { None } else { t.editing_id },
                position: t.position,
                content: t.content.clone(),
                font_size: t.font_size,
                style: t.style.clone(),
            }),
            presenting,
            show_grid: self.show_grid,
            theme,
        };

        div()
            .id("gpui-canvas-root")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .overflow_hidden()
            .cursor(self.current_cursor())
            .bg(theme.bg)
            .text_color(theme.text)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                this.on_key_down(ev, cx);
            }))
            .on_key_up(cx.listener(|this, ev: &KeyUpEvent, _, cx| {
                this.on_key_up(ev, cx);
            }))
            .child(
                div()
                    .id("canvas-surface")
                    .size_full()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                            this.on_pointer_down(MouseButton::Left, ev, window, cx);
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                            this.on_pointer_down(MouseButton::Middle, ev, window, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                        this.on_pointer_move(ev, cx);
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.finish_drag();
                            cx.notify();
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Middle,
                        cx.listener(|this, _, _, cx| {
                            this.finish_drag();
                            cx.notify();
                        }),
                    )
                    .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                        this.on_scroll(ev, cx);
                    }))
                    .on_pinch(cx.listener(|this, ev: &PinchEvent, _, cx| {
                        this.on_pinch(ev, cx);
                    }))
                    .child(canvas_layer(snapshot))
                    .child({
                        let weak = cx.weak_entity();
                        let entity = cx.entity();
                        let focus_handle = self.focus_handle.clone();
                        let editing_text = self.text_edit.is_some();
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                ui::reset_chrome_bounds();
                                if editing_text {
                                    window.handle_input(
                                        &focus_handle,
                                        ElementInputHandler::new(bounds, entity.clone()),
                                        cx,
                                    );
                                }
                                let weak = weak.clone();
                                window.on_mouse_event(
                                    move |event: &TouchDragEvent, phase, window, cx| {
                                        if phase != DispatchPhase::Bubble {
                                            return;
                                        }
                                        // Never steal touches that started on floating UI chrome
                                        // (toolbar, menu, inspector, presentation HUD buttons).
                                        // Note: GPUI's `mouse_hit_test` is stale during
                                        // `TouchPhase::Started`, so test recorded chrome bounds.
                                        if event.phase == TouchPhase::Started
                                            && ui::point_in_chrome(event.start_position)
                                        {
                                            return;
                                        }
                                        let _ = weak.update(cx, |this, cx| {
                                            this.on_touch_drag(event, window, cx);
                                        });
                                    },
                                );
                            },
                        )
                        .absolute()
                        .inset_0()
                        .size_full()
                    }),
            )
            .when(
                !presenting && self.scene.elements.is_empty() && !self.is_editing_text(),
                |d| d.child(ui::render_empty_hint(&theme)),
            )
            .when(!presenting, |d| {
                d.child(ui::render_file_badge(self, &theme, cx))
                    .child(ui::render_toolbar(self, &theme, cx))
                    .child(ui::render_actions(self, &theme, cx))
                    .child(ui::render_bottom_left_controls(self, &theme, cx))
                    .child(ui::render_status_pill(self, &theme, cx))
                    .when(self.show_inspector(), |d| {
                        d.child(ui::render_inspector(self, &theme, cx))
                    })
                    .when(self.menu_open, |d| {
                        d.child(ui::render_menu_popover(self, &theme, cx))
                    })
            })
            .when(presenting, |d| {
                d.child(ui::render_presentation_hud(self, &theme, cx))
            })
            .when(self.help_open, |d| {
                d.child(ui::render_help_modal(&theme, cx))
            })
            .when_some(self.active_toast().cloned(), |d, toast| {
                d.child(ui::render_toast(&toast, &theme))
            })
    }
}
