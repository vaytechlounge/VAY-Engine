//! Shared 2D camera and sprite resources for egui viewports.
use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle};
use glam::Vec2;

#[derive(Clone, Copy)]
pub struct Camera {
    pub zoom: f32,
    pub center: Vec2,
}
impl Camera {
    pub fn fit(size: Vec2) -> Self {
        Self {
            zoom: 1.,
            center: size * 0.5,
        }
    }
    pub fn constrain(&mut self, size: Vec2) {
        self.zoom = self.zoom.clamp(1., 4.);
        let half = size * (0.5 / self.zoom);
        self.center = self.center.clamp(half, size - half);
    }
    pub fn screen(&self, world: Vec2, origin: Pos2, scale: f32) -> Pos2 {
        let delta = (world - self.center) * scale * self.zoom;
        origin + egui::vec2(delta.x, delta.y)
    }
    pub fn world(&self, screen: Pos2, origin: Pos2, scale: f32) -> Vec2 {
        let delta = screen - origin;
        self.center + Vec2::new(delta.x, delta.y) / (scale * self.zoom)
    }
}

/// The texture is uploaded once and released after its last handle is dropped.
#[derive(Clone)]
pub struct Sprite(pub TextureHandle);
impl Sprite {
    pub fn png(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Result<Self, String> {
        let icon = eframe::icon_data::from_png_bytes(bytes).map_err(|e| e.to_string())?;
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        );
        Ok(Self(ctx.load_texture(
            name,
            image,
            egui::TextureOptions::LINEAR,
        )))
    }
    pub fn draw(&self, paint: &egui::Painter, rect: Rect, tint: Color32) {
        paint.image(
            self.0.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
            tint,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn camera_round_trip() {
        let mut cam = Camera::fit(Vec2::new(16., 9.));
        cam.zoom = 2.5;
        cam.center = Vec2::new(10., 6.);
        let p = Vec2::new(9.8, 5.7);
        let origin = egui::pos2(570., 380.);
        assert!(
            cam.world(cam.screen(p, origin, 47.), origin, 47.)
                .distance(p)
                < 0.0001
        );
    }
    #[test]
    fn camera_stays_inside() {
        let size = Vec2::new(16., 9.);
        let mut cam = Camera {
            zoom: 7.,
            center: Vec2::new(-10., 20.),
        };
        cam.constrain(size);
        assert_eq!(cam.center, Vec2::new(2., 7.875));
        cam.zoom = 1.;
        cam.constrain(size);
        assert_eq!(cam.center, size * 0.5);
    }
    #[test]
    fn rejects_corrupt_texture() {
        assert!(Sprite::png(&egui::Context::default(), "bad", b"invalid").is_err());
    }
}

/// Horizontal strip of square frames. Half-texel insets keep neighboring
/// frames out of the linear sampler at high zoom.
#[derive(Clone)]
pub struct Strip {
    pub sprite: Sprite,
    frames: usize,
}
impl Strip {
    pub fn new(sprite: Sprite) -> Result<Self, String> {
        let [w, h] = sprite.0.size();
        let frames = frame_count(w, h)?;
        Ok(Self { sprite, frames })
    }
    pub fn frames(&self) -> usize {
        self.frames
    }
    pub fn draw(&self, paint: &egui::Painter, rect: Rect, frame: usize) {
        self.draw_rotated(paint, rect, frame, 0.);
    }
    pub fn draw_rotated(&self, paint: &egui::Painter, rect: Rect, frame: usize, radians: f32) {
        let [w, h] = self.sprite.0.size();
        let x = (frame % self.frames) * h;
        let uv = Rect::from_min_max(
            egui::pos2((x as f32 + 0.5) / w as f32, 0.5 / h as f32),
            egui::pos2(((x + h) as f32 - 0.5) / w as f32, 1. - 0.5 / h as f32),
        );
        let mut mesh = egui::Mesh::with_texture(self.sprite.0.id());
        mesh.add_rect_with_uv(rect, uv, Color32::WHITE);
        mesh.rotate(egui::emath::Rot2::from_angle(radians), rect.center());
        paint.add(mesh);
    }
}
pub fn frame_count(width: usize, height: usize) -> Result<usize, String> {
    if height == 0 || width == 0 || width % height != 0 || width / height > 64 {
        return Err("Expected 1–64 square frames in a horizontal row".into());
    }
    Ok(width / height)
}

#[derive(Default)]
pub struct AnimationClock {
    frame: usize,
    fraction: f64,
}
impl AnimationClock {
    pub fn advance(&mut self, seconds: f64, fps: u8) {
        if seconds.is_finite() && seconds > 0. && fps > 0 {
            self.fraction += seconds.min(1.) * f64::from(fps);
            self.frame = self.frame.wrapping_add(self.fraction.floor() as usize);
            self.fraction = self.fraction.fract();
        }
    }
    pub fn frame(&self) -> usize {
        self.frame
    }
    pub fn seek(&mut self, frame: usize) {
        self.frame = frame;
        self.fraction = 0.;
    }
}
#[test]
fn fractional_time_and_pause() {
    let mut c = AnimationClock::default();
    c.advance(0.125, 12);
    assert_eq!(c.frame(), 1);
    c.advance(0.125, 12);
    assert_eq!(c.frame(), 3);
    c.advance(1., 0);
    c.advance(f64::NAN, 12);
    assert_eq!(c.frame(), 3);
    c.seek(6);
    assert_eq!(c.frame(), 6);
}
#[test]
fn validates_strip_geometry() {
    assert_eq!(frame_count(512, 64), Ok(8));
    for (w, h) in [(0, 1), (1, 0), (65, 1), (33, 16)] {
        assert!(frame_count(w, h).is_err());
    }
}
