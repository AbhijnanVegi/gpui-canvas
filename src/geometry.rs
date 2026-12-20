use serde::{Deserialize, Serialize};

pub const MIN_ZOOM: f32 = 0.1;
pub const MAX_ZOOM: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }

    pub fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }

    pub fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s)
    }

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn distance(self, other: Self) -> f32 {
        self.sub(other).length()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn from_points(a: Vec2, b: Vec2) -> Self {
        let min_x = a.x.min(b.x);
        let min_y = a.y.min(b.y);
        let max_x = a.x.max(b.x);
        let max_y = a.y.max(b.y);
        Self {
            x: min_x,
            y: min_y,
            w: max_x - min_x,
            h: max_y - min_y,
        }
    }

    pub fn normalized(self) -> Self {
        let x = if self.w < 0.0 { self.x + self.w } else { self.x };
        let y = if self.h < 0.0 { self.y + self.h } else { self.y };
        Self {
            x,
            y,
            w: self.w.abs(),
            h: self.h.abs(),
        }
    }

    pub fn left(self) -> f32 {
        self.x
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn top(self) -> f32 {
        self.y
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn center(self) -> Vec2 {
        Vec2::new(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    pub fn expand(self, margin: f32) -> Self {
        Self {
            x: self.x - margin,
            y: self.y - margin,
            w: self.w + margin * 2.0,
            h: self.h + margin * 2.0,
        }
    }

    pub fn union(self, other: Self) -> Self {
        let min_x = self.left().min(other.left());
        let min_y = self.top().min(other.top());
        let max_x = self.right().max(other.right());
        let max_y = self.bottom().max(other.bottom());
        Self {
            x: min_x,
            y: min_y,
            w: max_x - min_x,
            h: max_y - min_y,
        }
    }

    pub fn contains(self, p: Vec2) -> bool {
        let r = self.normalized();
        p.x >= r.x && p.x <= r.x + r.w && p.y >= r.y && p.y <= r.y + r.h
    }

    pub fn intersects(self, other: Self) -> bool {
        let a = self.normalized();
        let b = other.normalized();
        a.left() <= b.right()
            && a.right() >= b.left()
            && a.top() <= b.bottom()
            && a.bottom() >= b.top()
    }

    /// Excalidraw-style adaptive corner radius for rounded rectangles (in world units).
    pub fn corner_radius(self) -> f32 {
        let r = self.normalized();
        (r.w.min(r.h) * 0.18).min(24.0).max(0.0)
    }
}

/// Infinite canvas camera mapping between world space and screen space.
///
/// `screen = world * zoom + offset`
/// `world  = (screen - offset) / zoom`
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    pub offset: Vec2,
    pub zoom: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            offset: Vec2::ZERO,
            zoom: 1.0,
        }
    }
}

impl Viewport {
    pub fn world_to_screen(&self, world: Vec2) -> Vec2 {
        Vec2::new(
            world.x * self.zoom + self.offset.x,
            world.y * self.zoom + self.offset.y,
        )
    }

    pub fn screen_to_world(&self, screen: Vec2) -> Vec2 {
        let z = self.zoom.max(MIN_ZOOM);
        Vec2::new((screen.x - self.offset.x) / z, (screen.y - self.offset.y) / z)
    }

    pub fn pan_by(&mut self, screen_delta: Vec2) {
        self.offset = self.offset.add(screen_delta);
    }

    /// Zooms by `factor` while keeping the world point under `screen_anchor` fixed.
    pub fn zoom_at(&mut self, screen_anchor: Vec2, factor: f32) {
        let world_before = self.screen_to_world(screen_anchor);
        let next_zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.zoom = next_zoom;
        self.offset = Vec2::new(
            screen_anchor.x - world_before.x * next_zoom,
            screen_anchor.y - world_before.y * next_zoom,
        );
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Computes a viewport that centers and fits `world_rect` inside `screen_size` with padding.
    pub fn fit_rect(world_rect: Rect, screen_size: Vec2, padding: f32) -> Self {
        let r = world_rect.normalized();
        let avail_w = (screen_size.x - padding * 2.0).max(64.0);
        let avail_h = (screen_size.y - padding * 2.0).max(64.0);
        let zx = avail_w / r.w.max(1.0);
        let zy = avail_h / r.h.max(1.0);
        let zoom = zx.min(zy).clamp(MIN_ZOOM, MAX_ZOOM);
        let center = r.center();
        let offset = Vec2::new(
            screen_size.x * 0.5 - center.x * zoom,
            screen_size.y * 0.5 - center.y * zoom,
        );
        Self { offset, zoom }
    }

    pub fn lerp(self, target: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            offset: Vec2::new(
                self.offset.x + (target.offset.x - self.offset.x) * t,
                self.offset.y + (target.offset.y - self.offset.y) * t,
            ),
            zoom: self.zoom + (target.zoom - self.zoom) * t,
        }
    }
}

/// Constrains an end point relative to `start` so the resulting delta forms a square.
pub fn constrain_square(start: Vec2, end: Vec2) -> Vec2 {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let side = dx.abs().max(dy.abs());
    Vec2::new(
        start.x + if dx >= 0.0 { side } else { -side },
        start.y + if dy >= 0.0 { side } else { -side },
    )
}

/// Snaps `end` to the nearest 45-degree increment relative to `start`.
pub fn snap_angle_45(start: Vec2, end: Vec2) -> Vec2 {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-4 {
        return end;
    }
    let step = std::f32::consts::FRAC_PI_4;
    let angle = (dy.atan2(dx) / step).round() * step;
    Vec2::new(start.x + angle.cos() * len, start.y + angle.sin() * len)
}

/// Shortest distance from point `p` to line segment `a`..`b`.
pub fn dist_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b.sub(a);
    let len_sq = ab.x * ab.x + ab.y * ab.y;
    if len_sq < 1e-6 {
        return p.distance(a);
    }
    let ap = p.sub(a);
    let t = ((ap.x * ab.x + ap.y * ab.y) / len_sq).clamp(0.0, 1.0);
    let closest = Vec2::new(a.x + ab.x * t, a.y + ab.y * t);
    p.distance(closest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn screen_world_roundtrip() {
        let vp = Viewport {
            offset: Vec2::new(140.5, -82.25),
            zoom: 1.75,
        };
        let world = Vec2::new(-320.0, 512.75);
        let screen = vp.world_to_screen(world);
        let back = vp.screen_to_world(screen);
        assert!(approx(back.x, world.x));
        assert!(approx(back.y, world.y));
    }

    #[test]
    fn zoom_at_preserves_anchor() {
        let mut vp = Viewport {
            offset: Vec2::new(40.0, 60.0),
            zoom: 1.0,
        };
        let anchor = Vec2::new(320.0, 240.0);
        let before = vp.screen_to_world(anchor);
        vp.zoom_at(anchor, 2.5);
        let after = vp.screen_to_world(anchor);
        assert!(approx(before.x, after.x));
        assert!(approx(before.y, after.y));
        assert!(approx(vp.zoom, 2.5));
    }

    #[test]
    fn zoom_clamps_to_bounds() {
        let mut vp = Viewport::default();
        vp.zoom_at(Vec2::ZERO, 100.0);
        assert!(approx(vp.zoom, MAX_ZOOM));
        vp.zoom_at(Vec2::ZERO, 0.0001);
        assert!(approx(vp.zoom, MIN_ZOOM));
    }

    #[test]
    fn rect_normalized_and_contains() {
        let r = Rect {
            x: 50.0,
            y: 80.0,
            w: -30.0,
            h: -40.0,
        }
        .normalized();
        assert_eq!(r.x, 20.0);
        assert_eq!(r.y, 40.0);
        assert_eq!(r.w, 30.0);
        assert_eq!(r.h, 40.0);
        assert!(r.contains(Vec2::new(35.0, 60.0)));
        assert!(!r.contains(Vec2::new(10.0, 60.0)));
        assert!(r.intersects(Rect {
            x: 40.0,
            y: 70.0,
            w: 20.0,
            h: 20.0,
        }));
        assert!(!r.intersects(Rect {
            x: 100.0,
            y: 100.0,
            w: 20.0,
            h: 20.0,
        }));
    }

    #[test]
    fn dist_to_segment_cases() {
        let a = Vec2::new(0.0, 0.0);
        let b = Vec2::new(10.0, 0.0);
        assert!(approx(dist_to_segment(Vec2::new(5.0, 3.0), a, b), 3.0));
        assert!(approx(dist_to_segment(Vec2::new(-4.0, 0.0), a, b), 4.0));
        assert!(approx(dist_to_segment(Vec2::new(13.0, 4.0), a, b), 5.0));
    }

    #[test]
    fn rect_corner_radius_adapts() {
        let small = Rect {
            x: 0.0,
            y: 0.0,
            w: 40.0,
            h: 20.0,
        };
        assert!(approx(small.corner_radius(), 3.6));
        let large = Rect {
            x: 0.0,
            y: 0.0,
            w: 300.0,
            h: 200.0,
        };
        assert!(approx(large.corner_radius(), 24.0));
    }

    #[test]
    fn fit_rect_centers_and_scales() {
        let slide = Rect {
            x: 100.0,
            y: 50.0,
            w: 800.0,
            h: 400.0,
        };
        let vp = Viewport::fit_rect(slide, Vec2::new(1000.0, 600.0), 100.0);
        assert!(approx(vp.zoom, 1.0));
        let screen_center = vp.world_to_screen(slide.center());
        assert!(approx(screen_center.x, 500.0));
        assert!(approx(screen_center.y, 300.0));
    }

    #[test]
    fn angle_snap_45_degrees() {
        let snapped = snap_angle_45(Vec2::ZERO, Vec2::new(10.0, 1.0));
        assert!(approx(snapped.y, 0.0));
        let diag = snap_angle_45(Vec2::ZERO, Vec2::new(10.0, 9.0));
        assert!(approx(diag.x, diag.y));
    }
}
