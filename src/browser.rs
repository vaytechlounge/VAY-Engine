use super::art;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::path::Path;
use vay_engine::graphics::{frame_count, AnimationClock, Sprite, Strip};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Style {
    #[serde(default)]
    pub animator: Animator,
    #[serde(default)]
    pub timeline: Timeline,
    pub ball: String,
    pub peg: String,
    pub fps: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curve: Vec<f32>,
    #[serde(default)]
    pub effects: crate::effects::Effects,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            ball: "Orbit".into(),
            peg: "Jade".into(),
            fps: 12,
            animator: Default::default(),
            timeline: Default::default(),
            curve: vec![],
            effects: Default::default(),
        }
    }
}
impl Style {
    pub fn load(data: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct File {
            #[serde(default)]
            style: Style,
        }
        let mut s = serde_json::from_str::<File>(data)
            .map_err(|e| e.to_string())?
            .style;
        s.fps = s.fps.clamp(1, 30);
        crate::launch::validate(&s.curve)?;
        s.effects.validate()?;
        s.animator.validate()?;
        Ok(s)
    }
}
#[derive(Default)]
pub struct Browser {
    state: usize,
    pub open: bool,
    pub style: Style,
    pub clock: AnimationClock,
    items: Vec<(String, Strip)>,
    selected: usize,
    stopped: bool,
    notice: String,
}
pub(crate) fn png(bytes: &[u8], ctx: &egui::Context, name: &str) -> Result<Strip, String> {
    if bytes.len() < 24 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || &bytes[12..16] != b"IHDR" {
        return Err("Invalid PNG header".into());
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap()) as usize;
    let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap()) as usize;
    if w > 2048 || h > 512 {
        return Err("Maximum size 2048 × 512".into());
    }
    frame_count(w, h)?;
    Strip::new(Sprite::png(ctx, name, bytes)?)
}
impl Browser {
    pub fn stopped_reset(&mut self) {
        self.stopped = false;
        self.clock.seek(0);
    }
    pub fn from_board(data: &str) -> Self {
        Self {
            style: Style::load(data).expect("embedded style"),
            ..Default::default()
        }
    }
    pub fn refresh(&mut self, ctx: &egui::Context, dir: &Path) {
        self.selected = 0;
        self.items = vec![
            ("Orbit".into(), Strip::new(art::orbit(ctx)).unwrap()),
            (
                "Jade".into(),
                Strip::new(art::disc(ctx, "peg", super::MINT, true)).unwrap(),
            ),
            (
                "Amber".into(),
                Strip::new(art::disc(ctx, "ball", super::GOLD, false)).unwrap(),
            ),
        ];
        self.notice.clear();
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                self.notice = e.to_string();
                return;
            }
        };
        let mut paths: Vec<_> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
            .collect();
        paths.sort();
        if paths.len() > 32 {
            self.notice = "Showing first 32 PNG files. ".into();
        }
        for path in paths.into_iter().take(32) {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let result = path.metadata().map_err(|e| e.to_string()).and_then(|m| {
                if m.len() > 4 * 1024 * 1024 {
                    return Err("Exceeds 4 MiB".into());
                }
                png(
                    &std::fs::read(&path).map_err(|e| e.to_string())?,
                    ctx,
                    &name,
                )
            });
            match result {
                Ok(strip) => self.items.push((name, strip)),
                Err(e) => self.notice.push_str(&format!("{name}: {e}\n")),
            }
        }
    }
    // Share GPU handles within one editor context. Keep animation and style local.
    pub fn share_assets_from(&mut self, source: &Self) {
        self.items.clone_from(&source.items);
        self.notice.clone_from(&source.notice);
        self.selected = 0;
    }

    pub fn ensure(&mut self, ctx: &egui::Context) {
        if self.items.is_empty() {
            self.refresh(ctx, Path::new("sprites"));
        }
    }
    pub fn strip(&self, mobile: bool) -> &Strip {
        let name = if mobile {
            &self.style.ball
        } else {
            &self.style.peg
        };
        &self
            .items
            .iter()
            .find(|(n, _)| n == name)
            .unwrap_or(&self.items[if mobile { 2 } else { 1 }])
            .1
    }
    pub fn tick(&mut self, ctx: &egui::Context, playing: bool, active: bool) {
        self.ensure(ctx);
        let preview = self.open && self.items[self.selected].1.frames() > 1;
        let animated = self.strip(false).frames() > 1 || (active && self.strip(true).frames() > 1);
        let running = !self.stopped || (self.style.animator.enabled && !self.open);
        if running && ((playing && animated) || preview) {
            let fps = self.active_clip().map(|c| c.fps).unwrap_or(self.style.fps);
            self.clock.advance(ctx.input(|i| i.unstable_dt) as f64, fps);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(1. / fps as f64));
        }
    }
    pub fn window(&mut self, ctx: &egui::Context) {
        let mut open = self.open;
        egui::Window::new("Sprite browser")
            .open(&mut open)
            .resizable(false)
            .default_width(320.)
            .vscroll(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Sprites");
                    if ui.button("Refresh").clicked() {
                        self.refresh(ctx, Path::new("sprites"));
                    }
                });
                ui.small("Add PNGs to sprites/ and refresh. Use square frames in one row.");
                egui::ScrollArea::vertical()
                    .id_salt("sprite_list")
                    .max_height(148.)
                    .show(ui, |ui| {
                        for (i, (name, s)) in self.items.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let (r, thumbnail) = ui.allocate_exact_size(
                                    egui::Vec2::splat(30.),
                                    egui::Sense::click(),
                                );
                                s.draw(ui.painter(), r, 0);
                                if ui.selectable_label(i == self.selected, name).clicked()
                                    || thumbnail.clicked()
                                {
                                    self.selected = i;
                                    self.clock.seek(0);
                                }
                                ui.weak(format!("{} frames", s.frames()));
                            });
                        }
                    });
                ui.separator();
                let (name, s) = &self.items[self.selected];
                ui.horizontal(|ui| {
                    let (r, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(94.), egui::Sense::click());
                    s.draw(
                        ui.painter(),
                        r,
                        self.style.timeline.at(self.clock.frame(), s.frames()),
                    );
                    ui.vertical(|ui| {
                        ui.strong(name);
                        if ui.button("Use for balls").clicked() {
                            self.style.ball = name.clone();
                        }
                        if ui.button("Use for pegs").clicked() {
                            self.style.peg = name.clone();
                        }
                    });
                });
                if s.frames() > 1 {
                    ui.separator();
                    ui.strong("Timeline");
                    let timeline = &mut self.style.timeline;
                    let mut start = (timeline.first as usize + 1).min(s.frames());
                    let mut end = (timeline.last as usize + 1).clamp(start, s.frames());
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::DragValue::new(&mut start)
                                    .range(1..=end)
                                    .prefix("In "),
                            )
                            .changed()
                        {
                            timeline.first = (start - 1) as u8;
                            self.clock.seek(0);
                        }
                        if ui
                            .add(
                                egui::DragValue::new(&mut end)
                                    .range(start..=s.frames())
                                    .prefix("Out "),
                            )
                            .changed()
                        {
                            timeline.last = (end - 1) as u8;
                            self.clock.seek(0);
                        }
                        ui.checkbox(&mut timeline.reverse, "Ping-pong");
                        if ui.button("Full").clicked() {
                            *timeline = Timeline::default();
                            self.clock.seek(0);
                        }
                    });
                    egui::ScrollArea::horizontal()
                        .id_salt("timeline")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for n in 0..s.frames() {
                                    let (r, click) = ui.allocate_exact_size(
                                        egui::vec2(34., 48.),
                                        egui::Sense::click(),
                                    );
                                    let active = n == timeline.at(self.clock.frame(), s.frames());
                                    let inside = (start..=end).contains(&(n + 1));
                                    ui.painter().rect_filled(
                                        r,
                                        3.,
                                        if active {
                                            super::MINT.gamma_multiply(0.45)
                                        } else {
                                            super::INK
                                        },
                                    );
                                    s.draw(
                                        ui.painter(),
                                        egui::Rect::from_min_size(
                                            r.min + egui::vec2(3., 3.),
                                            egui::Vec2::splat(28.),
                                        ),
                                        n,
                                    );
                                    ui.painter().text(
                                        r.center_bottom(),
                                        egui::Align2::CENTER_BOTTOM,
                                        (n + 1).to_string(),
                                        egui::FontId::monospace(11.),
                                        if inside {
                                            super::MINT
                                        } else {
                                            egui::Color32::GRAY
                                        },
                                    );
                                    if inside && click.clicked() {
                                        self.stopped = true;
                                        self.clock.seek(n + 1 - start);
                                    }
                                }
                            });
                        });
                }
                ui.add(egui::Slider::new(&mut self.style.fps, 1..=30).text("FPS"));
                ui.horizontal(|ui| {
                    if ui
                        .button(if self.stopped {
                            "Play"
                        } else {
                            "Pause animation"
                        })
                        .clicked()
                    {
                        self.stopped = !self.stopped;
                    }
                    if ui.button("Step").clicked() {
                        self.stopped = true;
                        self.clock.seek(self.clock.frame().wrapping_add(1));
                    }
                    ui.label(format!(
                        "{} / {}",
                        1 + self.style.timeline.at(self.clock.frame(), s.frames()),
                        s.frames()
                    ));
                });
                for (role, n) in [("Ball", &self.style.ball), ("Peg", &self.style.peg)] {
                    if self.items.iter().any(|(k, _)| k == n) {
                        ui.label(format!("{role} · {n}"));
                    } else {
                        ui.colored_label(
                            super::GOLD,
                            format!("{role} · {n} missing, using default"),
                        );
                    }
                }
                if !self.notice.is_empty() {
                    ui.colored_label(super::GOLD, &self.notice);
                }
            });
        self.open = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn png_validation() {
        let ctx = egui::Context::default();
        assert_eq!(png(art::LOGO, &ctx, "logo").unwrap().frames(), 1);
        assert!(png(&art::LOGO[..20], &ctx, "short").is_err());
        let mut header = art::LOGO[..24].to_vec();
        header[16..20].copy_from_slice(&4096u32.to_be_bytes());
        assert!(png(&header, &ctx, "wide").is_err());
    }
    #[test]
    fn legacy_and_new_saves() {
        assert_eq!(Style::load(super::super::BOARD).unwrap(), Style::default());
        let mut app = super::super::DropLab::with_audio(None);
        app.browser.style.ball = "flame.png".into();
        app.browser.style.fps = 17;
        assert_eq!(Style::load(&app.json()).unwrap(), app.browser.style);
        assert_eq!(vay_engine::Scene::parse(&app.json()).unwrap(), app.scene);
    }
    #[test]
    fn refresh_handles_missing_and_broken_assets() {
        let ctx = egui::Context::default();
        let dir = std::env::temp_dir().join(format!("vay-sprites-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("good.png"), art::LOGO).unwrap();
        std::fs::write(dir.join("bad.png"), b"bad").unwrap();
        let mut b = Browser::default();
        b.refresh(&ctx, &dir);
        assert_eq!(b.items.len(), 4);
        assert!(b.notice.contains("bad.png"));
        let mut other = Browser::default();
        other.style.fps = 9;
        other.share_assets_from(&b);
        assert_eq!(other.style.fps, 9);
        assert_eq!(other.items[3].1.sprite.0.id(), b.items[3].1.sprite.0.id());
        assert_eq!(other.notice, b.notice);
        b.style.ball = "good.png".into();
        assert_eq!(b.strip(true).sprite.0.size(), [256, 256]);
        std::fs::remove_dir_all(&dir).unwrap();
        b.refresh(&ctx, &dir);
        assert_eq!(b.strip(true).sprite.0.size(), [128, 128]);
        assert_eq!(b.style.ball, "good.png");
    }
    #[test]
    fn preview_window_and_pause() {
        let ctx = egui::Context::default();
        let mut browser = Browser {
            open: true,
            ..Default::default()
        };
        let _ = ctx.run(Default::default(), |ctx| {
            browser.tick(ctx, true, true);
            browser.window(ctx);
            browser.stopped = true;
            browser.clock.seek(9);
            browser.tick(ctx, true, true);
            assert_eq!(browser.clock.frame(), 9);
            assert_eq!(browser.strip(true).frames(), 12);
        });
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    first: u8,
    last: u8,
    reverse: bool,
}
impl Default for Timeline {
    fn default() -> Self {
        Self {
            first: 0,
            last: 63,
            reverse: false,
        }
    }
}
impl Timeline {
    pub fn at(&self, tick: usize, count: usize) -> usize {
        let max = count.saturating_sub(1);
        let start = (self.first as usize).min(max);
        let end = (self.last as usize).clamp(start, max);
        let d = end - start;
        if !self.reverse || d == 0 {
            return start + tick % (d + 1);
        }
        let t = tick % (2 * d);
        start + t.min(2 * d - t)
    }
}
#[test]
fn timeline_bounds_and_pingpong() {
    let t = Timeline {
        first: 2,
        last: 4,
        reverse: true,
    };
    assert_eq!([0, 1, 2, 3, 4].map(|i| t.at(i, 8)), [2, 3, 4, 3, 2]);
    assert_eq!(t.at(100, 1), 0);
    assert_eq!(t.at(3, 2), 1);
}

impl Browser {
    pub fn png_names(&self) -> impl Iterator<Item = &str> {
        self.items.iter().skip(3).map(|(name, _)| name.as_str())
    }
    pub fn terrain(&self, key: &str) -> Option<&Strip> {
        self.items
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, s)| s)
    }
    pub fn terrain_panel(&mut self, ui: &mut egui::Ui, keys: &mut [String; 3]) {
        ui.collapsing("Tile textures", |ui| {
            ui.small("Square PNGs in sprites/ · first frame");
            if ui.button("Refresh files").clicked() {
                self.refresh(ui.ctx(), Path::new("sprites"));
            }
            for (label, key) in ["Floor", "Wall", "Trail"].into_iter().zip(keys) {
                ui.label(label);
                egui::ComboBox::from_id_salt(label)
                    .selected_text(if key.is_empty() {
                        "Default"
                    } else {
                        key.as_str()
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(key, String::new(), "Default");
                        for (name, s) in self.items.iter().skip(3) {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(
                                    egui::Vec2::splat(22.),
                                    egui::Sense::hover(),
                                );
                                s.draw(ui.painter(), r, 0);
                                ui.selectable_value(key, name.clone(), name);
                            });
                        }
                    });
                if !key.is_empty() && self.terrain(key).is_none() {
                    ui.colored_label(super::GOLD, "Missing texture");
                }
            }
            ui.label(&self.notice);
        });
    }
}

const STATES: [&str; 3] = ["Idle", "Falling", "Scoring"];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Clip {
    timeline: Timeline,
    fps: u8,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Animator {
    enabled: bool,
    clips: [Option<Clip>; 3],
}
impl Animator {
    pub fn validate(&self) -> Result<(), String> {
        if self.clips.iter().flatten().any(|c| {
            !(1..=30).contains(&c.fps) || c.timeline.first > c.timeline.last || c.timeline.last > 63
        }) {
            return Err("Invalid animation clip".into());
        }
        Ok(())
    }
}
impl Browser {
    pub fn transition(&mut self, falling: bool, scoring: bool) {
        let next = if scoring {
            2
        } else if falling {
            1
        } else {
            0
        };
        if self.state != next {
            self.state = next;
            if self.style.animator.enabled && !self.open {
                self.clock.seek(0);
            }
        }
    }
    fn active_clip(&self) -> Option<&Clip> {
        if self.style.animator.enabled && !self.open {
            self.style.animator.clips[self.state].as_ref()
        } else {
            None
        }
    }
    pub fn frame(&self, frames: usize) -> usize {
        self.active_clip()
            .map(|c| &c.timeline)
            .unwrap_or(&self.style.timeline)
            .at(self.clock.frame(), frames)
    }
    pub fn animator_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.style.animator.enabled, "Automatic states");
            ui.colored_label(super::MINT, STATES[self.state]);
            if ui.button("Edit timeline").clicked() {
                self.open = true;
            }
            ui.small("Set the timeline range and FPS, then capture. Close the browser to play.");
        });
        ui.horizontal_wrapped(|ui| {
            for (i, name) in STATES.iter().enumerate() {
                ui.group(|ui| {
                    ui.strong(*name);
                    let slot = &mut self.style.animator.clips[i];
                    if let Some(clip) = slot.as_ref() {
                        ui.label(format!(
                            "{}–{}  ·  {} fps{}",
                            clip.timeline.first + 1,
                            clip.timeline.last + 1,
                            clip.fps,
                            if clip.timeline.reverse { "  ↔" } else { "" }
                        ));
                    } else {
                        ui.weak("Default timeline");
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Capture").clicked() {
                            *slot = Some(Clip {
                                timeline: self.style.timeline.clone(),
                                fps: self.style.fps,
                            });
                            self.style.animator.enabled = true;
                        }
                        if ui.button("Clear").clicked() {
                            *slot = None;
                        }
                    });
                });
            }
        });
    }
    pub fn shelf(&mut self, ui: &mut egui::Ui, mut terrain: Option<&mut [String; 3]>) {
        self.ensure(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            ui.label("Drop PNG files into the editor");
            if ui.small_button("Refresh").clicked() {
                self.refresh(ui.ctx(), Path::new("sprites"));
            }
            if terrain.is_none() && ui.small_button("Sprite browser").clicked() {
                self.open = true;
            }
        });
        if terrain.is_some() && self.items.len() == 3 {
            ui.weak("Drop a PNG here to add your first terrain texture.");
        }
        egui::ScrollArea::horizontal()
            .id_salt("assets")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (index, (name, sprite)) in self.items.iter().enumerate() {
                        if terrain.is_some() && index < 3 {
                            continue;
                        }
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::Vec2::splat(46.),
                                    egui::Sense::hover(),
                                );
                                sprite.draw(ui.painter(), rect, 0);
                                ui.vertical(|ui| {
                                    ui.label(name);
                                    ui.horizontal(|ui| {
                                        if let Some(keys) = terrain.as_deref_mut() {
                                            for (n, role) in
                                                ["Floor", "Wall", "Trail"].iter().enumerate()
                                            {
                                                if ui.small_button(*role).clicked() {
                                                    keys[n] = name.clone();
                                                }
                                            }
                                        } else {
                                            if ui.small_button("Ball").clicked() {
                                                self.style.ball = name.clone();
                                            }
                                            if ui.small_button("Peg").clicked() {
                                                self.style.peg = name.clone();
                                            }
                                        }
                                    });
                                });
                            });
                        });
                    }
                });
            });
        if !self.notice.is_empty() {
            ui.colored_label(super::GOLD, &self.notice);
        }
    }
}

#[test]
fn animation_transitions_and_snapshot() {
    let mut b = Browser::default();
    b.style.animator.enabled = true;
    for i in 0..3 {
        b.style.animator.clips[i] = Some(Clip {
            fps: 8,
            timeline: Timeline {
                first: i as u8,
                last: i as u8,
                reverse: false,
            },
        });
    }
    assert_eq!(b.frame(12), 0);
    b.transition(true, false);
    assert_eq!(b.frame(12), 1);
    b.transition(true, true);
    assert_eq!(b.frame(12), 2);
    b.transition(false, false);
    assert_eq!(b.frame(12), 0);
    let data = serde_json::json!({"style":&b.style});
    assert_eq!(Style::load(&data.to_string()).unwrap(), b.style);
    b.style.animator.clips[0].as_mut().unwrap().fps = 0;
    assert!(b.style.animator.validate().is_err());
}
