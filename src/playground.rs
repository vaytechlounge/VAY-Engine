//! A small fixed-step 3D game. Only the ball moves. All solid surfaces
//! are axis-aligned boxes in world space. The editor scene stays untouched.
use super::{egui, Mat4, Object, OrbitCamera, Scene, Shape, Vec3};

use std::{io::Read, path::Path};

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Course {
    version: u8,
    x: f32,
    z: f32,
    azimuth: f32,
    height: f32,
    ambient: f32,
}

const DT: f64 = 1.0 / 120.0;
const RADIUS: f32 = 0.36;
const SPAWN: Vec3 = Vec3::new(-2.65, 0.37, 1.95);
const PAD: usize = 1;
const STRIPES: usize = 4;
const X_RANGE: std::ops::RangeInclusive<f32> = 1.2..=3.15;
const Z_RANGE: std::ops::RangeInclusive<f32> = -2.4..=-1.25;
const GOAL: Vec3 = Vec3::new(2.65, 0.003, -1.9);
const WALL: Vec3 = Vec3::new(0.27, 0.47, 0.68);
const STEP: Vec3 = Vec3::new(0.57, 0.44, 0.9);

#[derive(Clone, Copy)]
struct Block {
    pos: Vec3,
    half: Vec3,
    tint: Vec3,
}
const fn block(pos: [f32; 3], half: [f32; 3], tint: Vec3) -> Block {
    Block {
        pos: Vec3::from_array(pos),
        half: Vec3::from_array(half),
        tint,
    }
}
const SOLIDS: [Block; 8] = [
    block([0., -0.2, 0.], [4., 0.2, 3.25], Vec3::new(0.11, 0.19, 0.32)),
    block([-3.9, 0.35, 0.], [0.1, 0.35, 3.25], WALL),
    block([3.9, 0.35, 0.], [0.1, 0.35, 3.25], WALL),
    block([0., 0.35, -3.15], [3.8, 0.35, 0.1], WALL),
    block([0., 0.35, 3.15], [3.8, 0.35, 0.1], WALL),
    block([-1.88, 0.29, 0.25], [1.92, 0.29, 0.22], STEP),
    block([1.88, 0.29, -0.35], [1.92, 0.29, 0.22], STEP),
    block([0., 0.23, -1.85], [0.54, 0.23, 0.54], STEP),
];

// Project the upper edges of each box onto the arena floor. Rebuild this
// small mesh only when the light moves, including while play is paused.
fn floor_shadows(sun: Vec3) -> Shape {
    let mut faces = Vec::new();
    for block in &SOLIDS[1..] {
        let h = block.half;
        let top = block.pos + Vec3::Y * h.y;
        let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
            .map(|(x, z)| top + Vec3::new(x * h.x, 0., z * h.z));
        for j in 0..4 {
            let a = corners[j];
            let b = corners[(j + 1) % 4];
            let shade = |p: Vec3| {
                let q = p - sun * (p.y / sun.y);
                Vec3::new(q.x.clamp(-3.8, 3.8), 0.002, q.z.clamp(-3.05, 3.05))
            };
            let c = shade(a);
            let d = shade(b);
            let a = Vec3::new(a.x, 0.002, a.z);
            let b = Vec3::new(b.x, 0.002, b.z);
            for mut tri in [[a, b, c], [b, c, d]] {
                if (tri[1] - tri[0]).cross(tri[2] - tri[0]).y < 0. {
                    tri.swap(1, 2);
                }
                faces.push(tri);
            }
        }
    }
    Shape::Mesh(faces.into())
}

struct Ball {
    pos: Vec3,
    velocity: Vec3,
    grounded: bool,
}
impl Ball {
    // Closest point on each box gives a true sphere normal on edges and
    // corners. At the bounded speed below no step can cross a whole radius.
    fn resolve(&mut self, b: Block) {
        let near = (self.pos - b.pos).clamp(-b.half, b.half) + b.pos;
        let delta = self.pos - near;
        let d = delta.length();
        if d >= RADIUS || d <= f32::EPSILON {
            return;
        }
        let n = delta / d;
        self.pos += n * (RADIUS - d);
        let speed = self.velocity.dot(n);
        if speed < 0. {
            let bounce = if n.y > 0.65 { 0. } else { 0.22 };
            self.velocity -= n * ((1. + bounce) * speed);
        }
        self.grounded |= n.y > 0.65 && self.velocity.y <= 0.01;
    }
    fn step(&mut self, input: Vec3, jump: bool) {
        let dt = DT as f32;
        let aim = input.normalize_or_zero() * 4.7;
        let response = if self.grounded { 16. } else { 4. };
        let horizontal = Vec3::new(self.velocity.x, 0., self.velocity.z);
        self.velocity += (aim - horizontal) * (1. - (-response * dt).exp());
        if self.grounded && jump {
            self.velocity.y = 5.6;
        }
        self.velocity.y = (self.velocity.y - 13. * dt).max(-15.);
        self.pos += self.velocity * dt;
        self.grounded = false;
        for b in SOLIDS {
            self.resolve(b);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Edit,
    Playing,
    Paused,
    Finished,
}

pub(super) struct Playground {
    pub(super) scene: Scene,
    ball: Ball,
    previous: Vec3,
    remainder: f64,
    jump: bool,
    mode: Mode,
    ticks: u64,
    azimuth: f32,
    height: f32,
    pub(super) ambient: f32,
    notice: String,
    confirm_save: bool,
}

fn camera() -> OrbitCamera {
    OrbitCamera {
        target: Vec3::ZERO,
        yaw: 0.,
        pitch: 0.87,
        distance: 12.,
    }
}
impl Default for Playground {
    fn default() -> Self {
        let mut objects = Vec::new();
        let mut add = |name: &str, shape: Shape, pos, scale, color| {
            objects.push(Object {
                id: objects.len(),
                name: name.to_owned(),
                path: String::new(),
                parent: Mat4::IDENTITY,
                shape,
                pos,
                rot: Vec3::ZERO,
                scale,
                color,
            });
        };
        add(
            "Ball",
            Shape::Sphere,
            SPAWN,
            Vec3::splat(RADIUS),
            Vec3::new(1., 0.48, 0.11),
        );
        add(
            "Goal",
            Shape::Plane,
            GOAL,
            Vec3::new(0.60, 1., 0.60),
            Vec3::new(0.1, 1., 0.68),
        );
        // A contact marker shrinks as the ball rises above the nearest floor.
        let ring = |i: f32| {
            let angle = i * std::f32::consts::TAU / 32.;
            Vec3::new(angle.sin(), 0., angle.cos())
        };
        let disk = (0..32)
            .map(|i| [Vec3::ZERO, ring(i as f32), ring((i + 1) as f32)])
            .collect();
        add(
            "Contact",
            Shape::Mesh(disk),
            Vec3::new(SPAWN.x, 0.006, SPAWN.z),
            Vec3::new(0.34, 0.004, 0.34),
            Vec3::new(0.065, 0.1, 0.18),
        );
        add(
            "Shade",
            floor_shadows(Vec3::Y),
            Vec3::ZERO,
            Vec3::ONE,
            Vec3::new(0.046, 0.095, 0.17),
        );
        for i in -1..=1 {
            add(
                "Goal stripe",
                Shape::Plane,
                GOAL + Vec3::new(0., 0.0015, i as f32 * 0.24),
                Vec3::new(0.38, 1., 0.045),
                Vec3::new(0.74, 1., 0.95),
            );
        }
        for x in -4..4 {
            for z in -3..3 {
                let shade = if (x + z) % 2 == 0 { 1. } else { 0.88 };
                add(
                    "Tile",
                    Shape::Plane,
                    Vec3::new(x as f32 + 0.5, 0.001, z as f32 + 0.5),
                    Vec3::new(0.49, 1., 0.49),
                    Vec3::new(0.16, 0.27, 0.425) * shade,
                );
            }
        }
        for b in SOLIDS {
            add("Platform", Shape::Cube, b.pos, b.half, b.tint);
        }
        let mut game = Self {
            scene: Scene {
                objects,
                camera: camera(),
                ..Default::default()
            },
            ball: Ball {
                pos: SPAWN,
                velocity: Vec3::ZERO,
                grounded: false,
            },
            previous: SPAWN,
            remainder: 0.,
            jump: false,
            mode: Mode::Edit,
            ticks: 0,
            azimuth: -42.,
            height: 48.,
            ambient: 0.38,
            notice: String::new(),
            confirm_save: false,
        };
        game.update_shade();
        game
    }
}
impl Playground {
    fn course(&self) -> Course {
        Course {
            version: 1,
            x: self.pad().x,
            z: self.pad().z,
            azimuth: self.azimuth,
            height: self.height,
            ambient: self.ambient,
        }
    }

    fn reopen(&mut self, path: &Path) -> Result<(), String> {
        let mut bytes = Vec::new();
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        file.take(4097)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 4096 {
            return Err("Course exceeds 4 KiB".into());
        }
        let c: Course = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if c.version != 1
            || !X_RANGE.contains(&c.x)
            || !Z_RANGE.contains(&c.z)
            || !(-180.0..=180.0).contains(&c.azimuth)
            || !(5.0..=90.0).contains(&c.height)
            || !(0.1..=1.0).contains(&c.ambient)
        {
            return Err("Unsupported course version or settings".into());
        }
        self.reset_run(Mode::Edit);
        self.move_pad(c.x, c.z);
        self.azimuth = c.azimuth;
        self.height = c.height;
        self.ambient = c.ambient;
        self.update_shade();
        Ok(())
    }

    fn course_controls(&mut self, ui: &mut egui::Ui) {
        let path = Path::new(".vay-preview/copper-hop.json");
        ui.horizontal_wrapped(|ui| {
            let label = if self.confirm_save {
                "Replace save"
            } else {
                "Save course"
            };
            if ui.button(label).clicked() {
                if !self.confirm_save && path.exists() {
                    self.confirm_save = true;
                    self.notice = "Replace your saved goal and sunlight?".into();
                    return;
                }
                self.confirm_save = false;
                self.notice = match super::preview_edits::save_json(path, &self.course()) {
                    Ok(()) => "Saved goal and sunlight.".into(),
                    Err(e) => format!("Save failed: {e}"),
                };
            }
            if self.confirm_save {
                if ui.button("Cancel").clicked() {
                    self.confirm_save = false;
                    self.notice.clear();
                }
            } else if ui
                .button("Reopen")
                .on_hover_text("Restore saved goal and sunlight, replacing current edits")
                .clicked()
            {
                self.notice = match self.reopen(path) {
                    Ok(()) => "Restored goal and sunlight.".into(),
                    Err(e) => format!("Open failed: {e}"),
                };
            }
        });
        if !self.notice.is_empty() {
            ui.small(&self.notice);
        }
    }

    fn update_shade(&mut self) {
        let shape = floor_shadows(self.sun());
        self.scene.objects[3].shape = shape;
    }
    pub(super) fn sun(&self) -> Vec3 {
        let a = self.azimuth.to_radians();
        let h = self.height.to_radians();
        Vec3::new(a.sin() * h.cos(), h.sin(), a.cos() * h.cos())
    }

    fn pad(&self) -> Vec3 {
        self.scene.objects[PAD].pos
    }

    // The collision check reads the same center and half extents as the drawing.
    // Keep the whole pad inside the open area on the far side of the barriers.
    fn move_pad(&mut self, x: f32, z: f32) {
        if self.mode != Mode::Edit || !x.is_finite() || !z.is_finite() {
            return;
        }
        let pos = Vec3::new(
            x.clamp(*X_RANGE.start(), *X_RANGE.end()),
            GOAL.y,
            z.clamp(*Z_RANGE.start(), *Z_RANGE.end()),
        );
        self.scene.objects[PAD].pos = pos;
        for (i, stripe) in self.scene.objects[STRIPES..STRIPES + 3]
            .iter_mut()
            .enumerate()
        {
            stripe.pos = pos + Vec3::new(0., 0.0015, (i as f32 - 1.) * 0.24);
        }
    }

    pub(super) fn place_at(&mut self, rect: egui::Rect, point: egui::Pos2) {
        if self.mode != Mode::Edit {
            return;
        }
        let inv = self.scene.camera.viewport_matrix(rect).inverse();
        let uv = (point - rect.min) / rect.size();
        let p = Vec3::new(2. * uv.x - 1., 1. - 2. * uv.y, 0.);
        let from = inv.project_point3(p);
        let ray = inv.project_point3(p + Vec3::Z) - from;
        if ray.y >= -1e-5 {
            return;
        }
        let hit = from + ray * ((GOAL.y - from.y) / ray.y);
        if X_RANGE.contains(&hit.x) && Z_RANGE.contains(&hit.z) {
            self.move_pad(hit.x, hit.z);
        }
    }

    // Reset the moving body and clock only. The level, light and camera
    // belong to the editor and should survive every play/edit cycle.
    fn reset_run(&mut self, mode: Mode) {
        self.mode = mode;
        self.ball = Ball {
            pos: SPAWN,
            velocity: Vec3::ZERO,
            grounded: false,
        };
        self.previous = SPAWN;
        self.remainder = 0.;
        self.jump = false;
        self.ticks = 0;
        self.update_ball();
    }

    fn advance(&mut self, seconds: f64, dir: Vec3, jump: bool) {
        if self.mode != Mode::Playing {
            return;
        }
        self.jump |= jump;
        // Drop long stalls on window moves, sleep and debugger pauses.
        self.remainder += seconds.clamp(0., 0.1);
        while self.remainder + 1e-12 >= DT {
            self.remainder -= DT;
            self.ticks += 1;
            self.previous = self.ball.pos;
            self.ball.step(dir, std::mem::take(&mut self.jump));
            if self.ball.pos.y < -3. {
                self.reset_run(Mode::Playing);
                return;
            }
            let p = (self.ball.pos - self.pad()).abs();
            let half = self.scene.objects[PAD].scale;
            if p.x < half.x && p.z < half.z && self.ball.grounded && self.ball.pos.y < RADIUS + 0.02
            {
                self.mode = Mode::Finished;
                self.previous = self.ball.pos;
                break;
            }
        }
        self.update_ball();
    }

    fn update_ball(&mut self) {
        let p = self
            .previous
            .lerp(self.ball.pos, (self.remainder / DT).clamp(0., 1.) as f32);
        self.scene.objects[0].pos = p;
        let mut floor = 0.;
        for b in SOLIDS {
            let d = (p - b.pos).abs();
            let top = b.pos.y + b.half.y;
            if d.x < b.half.x && d.z < b.half.z && top < p.y && top > floor {
                floor = top;
            }
        }
        let shadow = &mut self.scene.objects[2];
        shadow.pos = Vec3::new(p.x, floor + 0.006, p.z);
        let r = (RADIUS - 0.12 * (p.y - floor - RADIUS)).clamp(0.13, RADIUS);
        shadow.scale = Vec3::new(r, 0.004, r);
    }

    pub(super) fn panel(&mut self, ctx: &egui::Context) {
        use egui::Key;
        let old_sun = self.sun();
        egui::SidePanel::left("play settings")
            .exact_width(217.)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Copper Hop");
                    if self.mode == Mode::Edit {
                        ui.label(
                            "Move the striped pad in the far corner with a click or the sliders.",
                        );
                        let mut goal = self.pad();
                        ui.add(
                            egui::Slider::new(&mut goal.x, X_RANGE)
                                .text("X")
                                .fixed_decimals(2),
                        );
                        ui.add(
                            egui::Slider::new(&mut goal.z, Z_RANGE)
                                .text("Z")
                                .fixed_decimals(2),
                        );
                        if goal != self.pad() {
                            self.move_pad(goal.x, goal.z);
                        }
                        ui.horizontal(|ui| {
                            if ui.button("Play").clicked() {
                                self.confirm_save = false;
                                self.notice.clear();
                                self.reset_run(Mode::Playing);
                            }
                            if ui.button("Reset goal").clicked() {
                                self.move_pad(GOAL.x, GOAL.z);
                            }
                        });
                        self.course_controls(ui);
                    } else {
                        ui.label("Jump the lavender walls and land on the striped mint pad.");
                        ui.horizontal_wrapped(|ui| {
                            match self.mode {
                                Mode::Playing if ui.button("Pause").clicked() => {
                                    self.mode = Mode::Paused
                                }
                                Mode::Paused if ui.button("Resume").clicked() => {
                                    self.mode = Mode::Playing
                                }
                                _ => {}
                            }
                            if ui.button("Restart").clicked() {
                                self.reset_run(Mode::Playing);
                            }
                            if ui.button("Edit goal").clicked() {
                                self.reset_run(Mode::Edit);
                            }
                        });
                        ui.label("WASD or arrows to move · Space to jump");
                        if self.mode == Mode::Finished {
                            ui.colored_label(
                                egui::Color32::LIGHT_GREEN,
                                format!("Finished in {:.2} s", self.ticks as f64 * DT),
                            );
                        } else {
                            ui.label(format!("Time   {:.2} s", self.ticks as f64 * DT));
                        }
                    }
                    ui.separator();
                    ui.heading("Sunlight");
                    ui.label("Direction");
                    ui.add(egui::Slider::new(&mut self.azimuth, -180.0..=180.0).suffix("°"));
                    ui.label("Elevation");
                    ui.add(egui::Slider::new(&mut self.height, 5.0..=90.0).suffix("°"));
                    ui.label("Ambient");
                    ui.add(egui::Slider::new(&mut self.ambient, 0.1..=1.0));
                    ui.horizontal(|ui| {
                        if ui.button("Reset light").clicked() {
                            self.azimuth = -42.;
                            self.height = 48.;
                            self.ambient = 0.38;
                        }
                        if ui.button("Reset view").clicked() {
                            self.scene.camera = camera();
                        }
                    });
                });
            });
        if old_sun != self.sun() {
            self.update_shade();
        }
        if self.mode == Mode::Playing && !ctx.input(|i| i.focused) {
            self.mode = Mode::Paused;
        }
        let (dir, jump, elapsed) = ctx.input(|i| {
            let held = |a, b| {
                if i.key_down(a) || i.key_down(b) {
                    1.
                } else {
                    0.
                }
            };
            (
                Vec3::new(
                    held(Key::D, Key::ArrowRight) - held(Key::A, Key::ArrowLeft),
                    0.,
                    held(Key::S, Key::ArrowDown) - held(Key::W, Key::ArrowUp),
                ),
                i.events.iter().any(|ev| {
                    matches!(
                        ev,
                        egui::Event::Key {
                            key: Key::Space,
                            pressed: true,
                            repeat: false,
                            ..
                        }
                    )
                }),
                i.unstable_dt as f64,
            )
        });
        if self.mode == Mode::Playing {
            let direction = glam::Quat::from_rotation_y(self.scene.camera.yaw) * dir;
            self.advance(elapsed, direction, jump);
            ctx.request_repaint_after(std::time::Duration::from_millis(8));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(hz: u32) -> Playground {
        let mut p = Playground::default();
        p.reset_run(Mode::Playing);
        for step in 0..hz * 2 {
            p.advance(
                1. / hz as f64,
                if step < hz / 2 { Vec3::X } else { Vec3::ZERO },
                step == hz / 2,
            );
        }
        p
    }
    #[test]
    fn physics_matches_at_30_60_and_144_hz() {
        let a = run(30);
        assert_eq!(a.ticks, 240);
        assert!(a.ball.grounded);
        for hz in [60, 144] {
            let b = run(hz);
            assert_eq!(a.ticks, b.ticks);
            assert!(a.ball.pos.abs_diff_eq(b.ball.pos, 1e-5));
            assert!(a.ball.velocity.abs_diff_eq(b.ball.velocity, 1e-5));
        }
    }
    #[test]
    fn physics_blocks_wall_jumps_once_and_drops_stalls() {
        let mut p = Playground::default();
        p.reset_run(Mode::Playing);
        p.advance(5., Vec3::ZERO, false);
        assert_eq!(p.ticks, 12);
        for _ in 0..100 {
            p.advance(DT, -Vec3::Z, false);
        }
        assert!(p.ball.grounded);
        assert!((p.ball.pos.z - 0.83).abs() < 0.002);
        p.advance(DT / 2., -Vec3::Z, true);
        p.advance(DT / 2., -Vec3::Z, false);
        assert!(p.ball.velocity.y > 5.);
        let speed = p.ball.velocity.y;
        p.advance(DT, -Vec3::Z, true);
        assert!(p.ball.velocity.y < speed);
        for _ in 0..110 {
            p.advance(DT, -Vec3::Z, false);
        }
        assert!(p.ball.pos.z < 0.);
        p.mode = Mode::Paused;
        let pos = p.ball.pos;
        p.advance(1., Vec3::X, true);
        assert_eq!(pos, p.ball.pos);
        p.reset_run(Mode::Playing);
        assert_eq!(p.ball.pos, SPAWN);
        assert_eq!(p.ticks, 0);
    }
    fn route(p: &mut Playground, right_ticks: u32) {
        p.reset_run(Mode::Playing);
        for _ in 0..right_ticks {
            p.advance(DT, Vec3::X, false);
        }
        for _ in 0..12 {
            p.advance(DT, -Vec3::Z, false);
        }
        for i in 0..140 {
            p.advance(DT, -Vec3::Z, i == 0);
        }
    }
    #[test]
    fn physics_can_reach_goal_by_steering_and_jumping() {
        let mut p = Playground::default();
        route(&mut p, 142);
        assert_eq!(p.mode, Mode::Finished, "ended at {:?}", p.ball.pos);
        let ticks = p.ticks;
        p.advance(0.1, Vec3::X, true);
        assert_eq!(p.ticks, ticks);
    }
    #[test]
    fn saved_course_restores_playable_goal_and_rejects_bad_files() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("hop-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("course.json");
        let mut p = Playground::default();
        p.move_pad(1.55, -2.);
        p.azimuth = 67.;
        p.height = 22.;
        p.ambient = 0.6;
        let saved = p.course();
        super::super::preview_edits::save_json(&path, &saved).unwrap();
        let mut restored = Playground::default();
        restored.reopen(&path).unwrap();
        assert_eq!(saved, restored.course());
        route(&mut restored, 110);
        assert_eq!(restored.mode, Mode::Finished);
        let ticks = restored.ticks;
        for corrupt in [b"{".to_vec(), vec![0; 4097]] {
            fs::write(&path, corrupt).unwrap();
            assert!(restored.reopen(&path).is_err());
        }
        let mut invalid = p.course();
        invalid.height = 0.;
        super::super::preview_edits::save_json(&path, &invalid).unwrap();
        assert!(restored.reopen(&path).is_err());
        invalid.height = 30.;
        invalid.version = 2;
        super::super::preview_edits::save_json(&path, &invalid).unwrap();
        assert!(restored.reopen(&path).is_err());
        assert_eq!(saved, restored.course());
        assert_eq!(restored.ticks, ticks);
        assert_eq!(restored.mode, Mode::Finished);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn moved_pad_changes_the_win_location_and_survives_restarts() {
        let mut p = Playground::default();
        p.move_pad(1.55, -2.);
        let goal = p.pad();
        assert_eq!(goal.x, 1.55);
        for stripe in &p.scene.objects[STRIPES..STRIPES + 3] {
            assert_eq!(stripe.pos.x, goal.x);
            assert!((stripe.pos.z - goal.z).abs() < 0.25);
        }
        p.advance(1., Vec3::X, true);
        assert_eq!(p.ticks, 0);
        route(&mut p, 142);
        assert_eq!(p.mode, Mode::Playing);
        p.move_pad(GOAL.x, GOAL.z);
        assert_eq!(p.pad(), goal);
        route(&mut p, 110);
        assert_eq!(p.mode, Mode::Finished, "ended at {:?}", p.ball.pos);
        p.reset_run(Mode::Edit);
        assert_eq!(p.pad(), goal);
        assert_eq!(p.ticks, 0);
        assert_eq!(p.ball.pos, SPAWN);
        p.move_pad(100., -100.);
        assert!(X_RANGE.contains(&p.pad().x) && Z_RANGE.contains(&p.pad().z));
    }

    #[test]
    fn pad_placement_tracks_the_camera_across_aspect_ratios() {
        let mut p = Playground::default();
        for aspect in [0.9, 1.3, 1.8, 2.1] {
            let rect =
                egui::Rect::from_min_size(egui::pos2(225., 36.), egui::vec2(360. * aspect, 360.));
            p.scene.camera.yaw += 0.12;
            let target = Vec3::new(1.3 + aspect * 0.4, GOAL.y, -2.2);
            let ndc = p.scene.camera.viewport_matrix(rect).project_point3(target);
            let point = rect.min + rect.size() * egui::vec2(0.5 + ndc.x * 0.5, 0.5 - ndc.y * 0.5);
            p.place_at(rect, point);
            assert!(p.pad().abs_diff_eq(target, 0.001));
            p.place_at(rect, rect.min);
            assert!(p.pad().abs_diff_eq(target, 0.001));
        }
    }

    #[test]
    fn shadow_faces_share_an_upward_normal_after_rotating_the_sun() {
        for angle in [-180., -90., -42., 0., 90., 180.] {
            let mut game = Playground::default();
            game.azimuth = angle;
            game.update_shade();
            for [a, b, c] in game.scene.objects[3].triangles() {
                assert!((b - a).cross(c - a).y >= 0.);
            }
        }
    }

    #[test]
    fn lighting_changes_color_without_changing_geometry_or_simulation() {
        let mut p = Playground::default();
        p.reset_run(Mode::Playing);
        let m = p.scene.camera.matrix(1.5);
        let before = p.scene.lit_vertices(m, p.sun(), p.ambient);
        p.azimuth += 180.;
        assert!(p.sun().is_normalized());
        let after = p.scene.lit_vertices(m, p.sun(), p.ambient);
        assert_ne!(before, after);
        for (a, b) in before.iter().zip(&after) {
            assert_eq!(a[..4], b[..4]);
        }
        let flat = p.scene.lit_vertices(m, p.sun(), 1.);
        assert_eq!(flat, p.scene.lit_vertices(m, Vec3::Y, 1.));
        assert_eq!(p.ticks, 0);
    }
}
