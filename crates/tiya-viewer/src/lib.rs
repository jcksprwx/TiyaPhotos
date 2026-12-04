//! High-performance photo viewport math (zoom, pan, rotate, flip) and navigation session for Tiya Photos.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tiya_core::Dimensions;

/// Background style behind transparent or letterboxed images.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ViewerBackground {
    #[default]
    DarkBlur,
    Obsidian,
    Checkerboard,
    Slate,
    LightPaper,
}

/// Cubic/Quartic ease-out curve for smooth Picasa-style photo open & zoom animations.
#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(4)
}

/// Viewport transform state for the active photo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewportTransform {
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub rotation_quarters: i32,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
}

impl Default for ViewportTransform {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            rotation_quarters: 0,
            flip_horizontal: false,
            flip_vertical: false,
        }
    }
}

impl ViewportTransform {
    /// Compute the zoom factor that fits `image` cleanly inside `viewport`.
    pub fn fit_zoom(image: Dimensions, viewport: (f32, f32)) -> f32 {
        if image.width == 0 || image.height == 0 || viewport.0 <= 0.0 || viewport.1 <= 0.0 {
            return 1.0;
        }
        let sx = viewport.0 / image.width as f32;
        let sy = viewport.1 / image.height as f32;
        sx.min(sy).min(1.0)
    }

    pub fn fit_to_window(&mut self, image: Dimensions, viewport: (f32, f32)) {
        self.zoom = Self::fit_zoom(image, viewport);
        self.pan_x = 0.0;
        self.pan_y = 0.0;
    }

    pub fn actual_size(&mut self) {
        self.zoom = 1.0;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
    }

    /// Zoom around a cursor position `(cursor_x, cursor_y)` relative to viewport center.
    pub fn zoom_around_cursor(&mut self, factor: f32, cursor_x: f32, cursor_y: f32) {
        let old_zoom = self.zoom.max(0.01);
        let new_zoom = (old_zoom * factor).clamp(0.05, 32.0);
        let scale = new_zoom / old_zoom;
        self.pan_x = cursor_x - (cursor_x - self.pan_x) * scale;
        self.pan_y = cursor_y - (cursor_y - self.pan_y) * scale;
        self.zoom = new_zoom;
    }

    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        self.pan_x += dx;
        self.pan_y += dy;
    }

    pub fn rotate_left(&mut self) {
        self.rotation_quarters = (self.rotation_quarters + 3) % 4;
    }

    pub fn rotate_right(&mut self) {
        self.rotation_quarters = (self.rotation_quarters + 1) % 4;
    }

    pub fn toggle_flip_horizontal(&mut self) {
        self.flip_horizontal = !self.flip_horizontal;
    }

    pub fn toggle_flip_vertical(&mut self) {
        self.flip_vertical = !self.flip_vertical;
    }
}

/// Active viewer playlist and navigation state.
#[derive(Debug, Clone, Default)]
pub struct ViewerSession {
    pub items: Vec<PathBuf>,
    pub current_index: usize,
    pub transform: ViewportTransform,
    pub target_transform: ViewportTransform,
    pub slideshow_active: bool,
    pub is_fullscreen: bool,
    pub show_filmstrip: bool,
    pub fit_to_window: bool,
}

impl ViewerSession {
    pub fn from_items(items: Vec<PathBuf>, current_index: usize) -> Self {
        let clamped = if items.is_empty() {
            0
        } else {
            current_index.min(items.len() - 1)
        };
        Self {
            items,
            current_index: clamped,
            transform: ViewportTransform::default(),
            target_transform: ViewportTransform::default(),
            slideshow_active: false,
            is_fullscreen: false,
            show_filmstrip: true,
            fit_to_window: true,
        }
    }

    pub fn current_path(&self) -> Option<&Path> {
        self.items.get(self.current_index).map(PathBuf::as_path)
    }

    /// Returns true if current transform has settled to target_transform.
    pub fn is_settled(&self) -> bool {
        (self.transform.zoom - self.target_transform.zoom).abs() < 0.0005
            && (self.transform.pan_x - self.target_transform.pan_x).abs() < 0.25
            && (self.transform.pan_y - self.target_transform.pan_y).abs() < 0.25
    }

    /// Frame-rate independent exponential smoothing toward `target_transform`.
    pub fn step_smooth(&mut self, dt_secs: f32) {
        let alpha = 1.0 - (-18.0 * dt_secs.clamp(0.001, 0.05)).exp();
        self.transform.zoom += (self.target_transform.zoom - self.transform.zoom) * alpha;
        self.transform.pan_x += (self.target_transform.pan_x - self.transform.pan_x) * alpha;
        self.transform.pan_y += (self.target_transform.pan_y - self.transform.pan_y) * alpha;
        self.transform.rotation_quarters = self.target_transform.rotation_quarters;
        self.transform.flip_horizontal = self.target_transform.flip_horizontal;
        self.transform.flip_vertical = self.target_transform.flip_vertical;

        if self.is_settled() {
            self.transform = self.target_transform;
        }
    }

    pub fn snap_transform(&mut self, t: ViewportTransform) {
        self.transform = t;
        self.target_transform = t;
    }

    pub fn next(&mut self) -> Option<&Path> {
        if self.items.is_empty() {
            return None;
        }
        self.current_index = (self.current_index + 1) % self.items.len();
        self.fit_to_window = true;
        self.snap_transform(ViewportTransform::default());
        self.current_path()
    }

    pub fn prev(&mut self) -> Option<&Path> {
        if self.items.is_empty() {
            return None;
        }
        self.current_index = if self.current_index == 0 {
            self.items.len() - 1
        } else {
            self.current_index - 1
        };
        self.fit_to_window = true;
        self.snap_transform(ViewportTransform::default());
        self.current_path()
    }

    pub fn select(&mut self, index: usize) -> Option<&Path> {
        if index < self.items.len() {
            self.current_index = index;
            self.fit_to_window = true;
            self.snap_transform(ViewportTransform::default());
            self.current_path()
        } else {
            None
        }
    }

    /// Returns adjacent paths (`+1, -1, +2, -2`) to preload in background.
    pub fn preload_neighbors(&self) -> Vec<PathBuf> {
        let len = self.items.len();
        if len <= 1 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(4);
        let mut push_unique = |idx: usize| {
            let p = &self.items[idx];
            if idx != self.current_index && !out.contains(p) {
                out.push(p.clone());
            }
        };
        for offset in 1..=2 {
            let next_idx = (self.current_index + offset) % len;
            let prev_idx = (self.current_index + len - (offset % len)) % len;
            push_unique(next_idx);
            push_unique(prev_idx);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_zoom_preserves_anchor_point() {
        let mut vt = ViewportTransform::default();
        vt.zoom_around_cursor(2.0, 100.0, 50.0);
        assert_eq!(vt.zoom, 2.0);
        assert_eq!(vt.pan_x, -100.0);
        assert_eq!(vt.pan_y, -50.0);
    }

    #[test]
    fn rotation_wraps_modulo_four() {
        let mut vt = ViewportTransform::default();
        vt.rotate_left();
        assert_eq!(vt.rotation_quarters, 3);
        vt.rotate_right();
        assert_eq!(vt.rotation_quarters, 0);
    }

    #[test]
    fn session_navigation_and_preload_work() {
        let items = vec![
            PathBuf::from("a.jpg"),
            PathBuf::from("b.jpg"),
            PathBuf::from("c.jpg"),
        ];
        let mut session = ViewerSession::from_items(items, 0);
        assert_eq!(session.current_path(), Some(Path::new("a.jpg")));
        assert_eq!(session.preload_neighbors().len(), 2);
        assert_eq!(session.prev(), Some(Path::new("c.jpg")));
        assert_eq!(session.next(), Some(Path::new("a.jpg")));
    }
}
