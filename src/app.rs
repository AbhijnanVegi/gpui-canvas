use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::{
    Context, CursorStyle, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    KeyUpEvent, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Render, ScrollEvent,
    Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::geometry::{Rect, Vec2, constrain_square, snap_angle_45};
use crate::hit_test::hit_test_scene;
use crate::io::{default_svg_path, export_svg_to_file, load_scene, save_scene};
use crate::render::{ActiveTextRender, CanvasTheme, RenderSnapshot, canvas_layer};
use crate::scene::{
    Element, ElementKind, History, Scene, Style, TEXT_FONT_SIZE, Tool, format_hex,
};
use crate::ui;

const FREEHAND_MIN_DIST_PX: f32 = 2.0;
const DOUBLE_CLICK_WINDOW: Duration = Duration::from_millis(350);
const DOUBLE_CLICK_MAX_DIST_PX: f32 = 6.0;

#[derive(Debug, Clone)]
enum DragAction {
    Pan {
        last_screen: Vec2,
    },
    MoveElement {
        id: u64,
        last_world: Vec2,
        moved: bool,
        pre_drag_snapshot: Vec<Element>,
    },
    DrawRect {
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
}

#[derive(Debug, Clone)]
struct TextEditState {
    editing_id: Option<u64>,
    position: Vec2,
    content: String,
    font_size: f32,
    style: Style,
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
    pub style: Style,
    pub arrowhead_default: bool,
    pub selected_id: Option<u64>,
    pub file_path: PathBuf,
    pub dirty: bool,
    pub dark_mode: bool,
    pub toast: Option<Toast>,
    pub last_viewport_size: Vec2,
    space_held: bool,
    drag: Option<DragAction>,
    text_edit: Option<TextEditState>,
    last_click: Option<(Instant, Vec2, Option<u64>)>,
}

impl Focusable for CanvasApp {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl CanvasApp {
    pub fn new(file_path: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let (scene, toast) = if file_path.exists() {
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

        Self {
            focus_handle,
            scene,
            history: History::default(),
            tool: Tool::Select,
            style: Style::default(),
            arrowhead_default: true,
            selected_id: None,
            file_path,
            dirty: false,
            dark_mode: true,
            toast,
            last_viewport_size: Vec2::new(1280.0, 800.0),
            space_held: false,
            drag: None,
            text_edit: None,
            last_click: None,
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
        cx.notify();
    }

    pub fn set_stroke_color(&mut self, rgb: u32, cx: &mut Context<Self>) {
        let hex = format_hex(rgb);
        self.style.stroke_color = hex.clone();
        if let Some(edit) = &mut self.text_edit {
            edit.style.stroke_color = hex.clone();
        }
        if let Some(id) = self.selected_id
            && self.text_edit.is_none()
        {
            self.record_history();
            if let Some(el) = self.scene.find_mut(id) {
                el.style.stroke_color = hex;
                self.dirty = true;
            }
        }
        cx.notify();
    }

    pub fn set_stroke_width(&mut self, width: f32, cx: &mut Context<Self>) {
        self.style.stroke_width = width;
        if let Some(id) = self.selected_id {
            self.record_history();
            if let Some(el) = self.scene.find_mut(id) {
                el.style.stroke_width = width;
                self.dirty = true;
            }
        }
        cx.notify();
    }

    pub fn toggle_fill(&mut self, cx: &mut Context<Self>) {
        let next = !self.style.filled;
        self.style.filled = next;
        if let Some(id) = self.selected_id {
            self.record_history();
            if let Some(el) = self.scene.find_mut(id) {
                el.style.filled = next;
                self.dirty = true;
            }
        }
        cx.notify();
    }

    pub fn toggle_arrowhead(&mut self, cx: &mut Context<Self>) {
        let next = !self.arrowhead_default;
        self.arrowhead_default = next;
        if let Some(id) = self.selected_id {
            let is_arrow = matches!(
                self.scene.find(id).map(|e| &e.kind),
                Some(ElementKind::Arrow { .. })
            );
            if is_arrow {
                self.record_history();
                if let Some(el) = self.scene.find_mut(id)
                    && let ElementKind::Arrow { arrowhead, .. } = &mut el.kind
                {
                    *arrowhead = next;
                    self.dirty = true;
                }
            }
        }
        cx.notify();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        cx.notify();
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if self.text_edit.is_some() {
            self.commit_text_edit();
        }
        if let Some(prev) = self.history.undo(self.scene.elements.clone()) {
            self.scene.elements = prev;
            if self
                .selected_id
                .is_some_and(|id| self.scene.find(id).is_none())
            {
                self.selected_id = None;
            }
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
            if self
                .selected_id
                .is_some_and(|id| self.scene.find(id).is_none())
            {
                self.selected_id = None;
            }
            self.dirty = true;
            self.show_toast("Redo", false);
        }
        cx.notify();
    }

    pub fn delete_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_id.take() {
            self.record_history();
            self.scene.remove(id);
            self.dirty = true;
            cx.notify();
        }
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
                self.show_toast(format!("Saved {}", self.file_path.display()), false);
            }
            Err(err) => {
                self.show_toast(format!("Save failed: {err}"), true);
            }
        }
        cx.notify();
    }

    pub fn load_from_disk(&mut self, cx: &mut Context<Self>) {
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
                self.selected_id = None;
                self.dirty = false;
                self.show_toast(format!("Loaded {}", self.file_path.display()), false);
            }
            Err(err) => {
                self.show_toast(format!("Load failed: {err}"), true);
            }
        }
        cx.notify();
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

    pub fn selected_is_arrow(&self) -> bool {
        self.selected_id
            .and_then(|id| self.scene.find(id))
            .is_some_and(|el| matches!(el.kind, ElementKind::Arrow { .. }))
    }

    pub fn active_arrowhead(&self) -> bool {
        if let Some(el) = self.selected_id.and_then(|id| self.scene.find(id))
            && let ElementKind::Arrow { arrowhead, .. } = el.kind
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
        let trimmed = edit.content.trim_end();
        if let Some(id) = edit.editing_id {
            self.record_history();
            if trimmed.is_empty() {
                self.scene.remove(id);
                if self.selected_id == Some(id) {
                    self.selected_id = None;
                }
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
            self.selected_id = Some(id);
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
            self.selected_id = Some(id);
            self.text_edit = Some(TextEditState {
                editing_id: Some(id),
                position,
                content,
                font_size,
                style: el.style,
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
            DragAction::DrawEllipse { start, current } => ElementKind::Ellipse {
                rect: Rect::from_points(*start, *current),
            },
            DragAction::DrawFreehand { points } => ElementKind::Freehand {
                points: points.clone(),
            },
            DragAction::DrawArrow { start, current } => ElementKind::Arrow {
                start: *start,
                end: *current,
                arrowhead: self.arrowhead_default,
            },
            DragAction::Pan { .. } | DragAction::MoveElement { .. } => return None,
        };
        Some(Element {
            id: 0,
            kind,
            style: self.style.clone(),
        })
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
        let world = self.scene.viewport.screen_to_world(screen);

        if button == MouseButton::Middle || (button == MouseButton::Left && self.space_held) {
            self.drag = Some(DragAction::Pan { last_screen: screen });
            cx.notify();
            return;
        }
        if button != MouseButton::Left {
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
            Tool::Select => {
                let tol = 8.0 / self.scene.viewport.zoom.max(0.25);
                let hit = hit_test_scene(&self.scene, world, tol);

                // Double-click text to edit inline.
                let now = Instant::now();
                let is_double = self.last_click.is_some_and(|(t, p, prev_id)| {
                    now.duration_since(t) <= DOUBLE_CLICK_WINDOW
                        && p.distance(screen) <= DOUBLE_CLICK_MAX_DIST_PX
                        && prev_id == hit
                });
                self.last_click = Some((now, screen, hit));

                if is_double && let Some(id) = hit && self.begin_text_edit_existing(id) {
                    cx.notify();
                    return;
                }

                self.selected_id = hit;
                if let Some(id) = hit {
                    if let Some(el) = self.scene.find(id) {
                        self.style = el.style.clone();
                    }
                    self.drag = Some(DragAction::MoveElement {
                        id,
                        last_world: world,
                        moved: false,
                        pre_drag_snapshot: self.scene.elements.clone(),
                    });
                }
            }
            Tool::Rect => {
                self.selected_id = None;
                self.drag = Some(DragAction::DrawRect {
                    start: world,
                    current: world,
                });
            }
            Tool::Ellipse => {
                self.selected_id = None;
                self.drag = Some(DragAction::DrawEllipse {
                    start: world,
                    current: world,
                });
            }
            Tool::Freehand => {
                self.selected_id = None;
                self.drag = Some(DragAction::DrawFreehand {
                    points: vec![world],
                });
            }
            Tool::Arrow => {
                self.selected_id = None;
                self.drag = Some(DragAction::DrawArrow {
                    start: world,
                    current: world,
                });
            }
            Tool::Text => {
                self.selected_id = None;
                self.text_edit = Some(TextEditState {
                    editing_id: None,
                    position: world,
                    content: String::new(),
                    font_size: TEXT_FONT_SIZE,
                    style: self.style.clone(),
                });
            }
        }
        cx.notify();
    }

    fn on_pointer_move(&mut self, ev: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.drag.is_none() {
            return;
        }
        // Cancel stale drags if the pointer was released outside the window.
        let button_held = matches!(
            ev.pressed_button,
            Some(MouseButton::Left | MouseButton::Middle)
        );
        if !button_held {
            self.finish_drag();
            cx.notify();
            return;
        }

        let screen = Vec2::new(f32::from(ev.position.x), f32::from(ev.position.y));
        let world = self.scene.viewport.screen_to_world(screen);
        let shift = ev.modifiers.shift;
        let zoom = self.scene.viewport.zoom;

        match self.drag.as_mut() {
            Some(DragAction::Pan { last_screen }) => {
                let delta = screen.sub(*last_screen);
                self.scene.viewport.pan_by(delta);
                *last_screen = screen;
            }
            Some(DragAction::MoveElement {
                id,
                last_world,
                moved,
                ..
            }) => {
                let delta = world.sub(*last_world);
                if delta.length() > 1e-4 {
                    if let Some(el) = self.scene.find_mut(*id) {
                        el.translate(delta);
                    }
                    *last_world = world;
                    *moved = true;
                }
            }
            Some(DragAction::DrawRect { start, current })
            | Some(DragAction::DrawEllipse { start, current }) => {
                *current = if shift {
                    constrain_square(*start, world)
                } else {
                    world
                };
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
            None => {}
        }
        cx.notify();
    }

    fn finish_drag(&mut self) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        match drag {
            DragAction::Pan { .. } => {}
            DragAction::MoveElement {
                moved,
                pre_drag_snapshot,
                ..
            } => {
                if moved {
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
                    self.selected_id = Some(id);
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
                    self.selected_id = Some(id);
                    self.dirty = true;
                }
            }
            DragAction::DrawFreehand { points } => {
                if !points.is_empty() {
                    self.record_history();
                    let id = self
                        .scene
                        .push_element(ElementKind::Freehand { points }, self.style.clone());
                    self.selected_id = Some(id);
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
                            arrowhead: self.arrowhead_default,
                        },
                        self.style.clone(),
                    );
                    self.selected_id = Some(id);
                    self.dirty = true;
                }
            }
        }
    }

    fn on_scroll(&mut self, ev: &ScrollEvent, cx: &mut Context<Self>) {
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

    fn on_key_down(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = ev.keystroke.key.as_str();
        let ctrl = ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;
        let shift = ev.keystroke.modifiers.shift;
        let alt = ev.keystroke.modifiers.alt;

        // Inline text editing mode captures normal typing keys.
        if let Some(edit) = &mut self.text_edit {
            if key == "escape" {
                self.commit_text_edit();
                cx.notify();
                return;
            }
            if key == "enter" {
                if ctrl {
                    self.commit_text_edit();
                } else {
                    edit.content.push('\n');
                }
                cx.notify();
                return;
            }
            if key == "backspace" {
                edit.content.pop();
                cx.notify();
                return;
            }
            if key == "space" {
                edit.content.push(' ');
                cx.notify();
                return;
            }
            if !ctrl && !alt {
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

        if key == "space" && !ctrl && !alt {
            self.space_held = true;
            cx.notify();
            return;
        }

        // Ctrl/Cmd shortcuts
        if ctrl {
            match key {
                "z" if shift => self.redo(cx),
                "z" => self.undo(cx),
                "y" => self.redo(cx),
                "s" => self.save_to_disk(cx),
                "o" => self.load_from_disk(cx),
                "e" => self.export_svg(cx),
                "=" | "+" => self.zoom_by(1.2, None, cx),
                "-" | "_" => self.zoom_by(1.0 / 1.2, None, cx),
                "0" => self.reset_view(cx),
                _ => {}
            }
            return;
        }

        if alt {
            return;
        }

        match key {
            "v" | "1" => self.set_tool(Tool::Select, cx),
            "r" | "2" => self.set_tool(Tool::Rect, cx),
            "e" | "3" => self.set_tool(Tool::Ellipse, cx),
            "p" | "4" => self.set_tool(Tool::Freehand, cx),
            "a" | "5" => self.set_tool(Tool::Arrow, cx),
            "t" | "6" => self.set_tool(Tool::Text, cx),
            "escape" => {
                if self.drag.is_some() {
                    self.drag = None;
                } else {
                    self.selected_id = None;
                    self.tool = Tool::Select;
                }
                cx.notify();
            }
            "delete" | "backspace" => {
                self.delete_selected(cx);
            }
            "enter" => {
                if let Some(id) = self.selected_id
                    && self.begin_text_edit_existing(id)
                {
                    cx.notify();
                }
            }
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

    fn current_cursor(&self) -> CursorStyle {
        if matches!(self.drag, Some(DragAction::Pan { .. })) {
            return CursorStyle::ClosedHand;
        }
        if self.space_held {
            return CursorStyle::OpenHand;
        }
        match self.tool {
            Tool::Select => {
                if matches!(self.drag, Some(DragAction::MoveElement { .. })) {
                    CursorStyle::ClosedHand
                } else {
                    CursorStyle::Arrow
                }
            }
            Tool::Text => CursorStyle::IBeam,
            Tool::Rect | Tool::Ellipse | Tool::Freehand | Tool::Arrow => CursorStyle::Crosshair,
        }
    }
}

pub fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("scene.json")
        .to_string()
}

impl Render for CanvasApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let win_size = window.bounds().size;
        self.last_viewport_size = Vec2::new(f32::from(win_size.width), f32::from(win_size.height));

        let theme = self.theme();
        let snapshot = RenderSnapshot {
            viewport: self.scene.viewport,
            elements: self.scene.elements.clone(),
            selected_id: self.selected_id,
            draft: self.current_draft(),
            active_text: self.text_edit.as_ref().map(|t| ActiveTextRender {
                editing_id: t.editing_id,
                position: t.position,
                content: t.content.clone(),
                font_size: t.font_size,
                style: t.style.clone(),
            }),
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
                    .child(canvas_layer(snapshot)),
            )
            // Subtle empty-state hint
            .when(self.scene.elements.is_empty() && !self.is_editing_text(), |d| {
                d.child(ui::render_empty_hint(&theme))
            })
            // Floating HUD overlays
            .child(ui::render_file_badge(self, &theme))
            .child(ui::render_toolbar(self, &theme, cx))
            .child(ui::render_actions(self, &theme, cx))
            .child(ui::render_style_bar(self, &theme, cx))
            .child(ui::render_zoom_bar(self, &theme, cx))
            .when_some(self.active_toast().cloned(), |d, toast| {
                d.child(ui::render_toast(&toast, &theme))
            })
    }
}
