const VAY: &str = r#"
█████████                                █████████         █████████
 █▓▓▓▓▓▓▓█                   ██           █▓▓▓▓▓▓▓█       █▓▓▓▓▓▓▓█
  █▓▓▓▓▓▓▓█                 █▓▓█           █▓▓▓▓▓▓▓█     █▓▓▓▓▓▓▓█
   █▓▓▓▓▓▓▓█               █▓▓▓▓█           █▓▓▓▓▓▓▓█   █▓▓▓▓▓▓▓█
    █▓▓▓▓▓▓▓█             █▓▓▓▓▓▓█           █▓▓▓▓▓▓▓█ █▓▓▓▓▓▓▓█
     █▓▓▓▓▓▓▓█           █▓▓▓▓▓▓▓▓█           █▓▓▓▓▓▓▓█▓▓▓▓▓▓▓█
      █▓▓▓▓▓▓▓█         █▓▓▓▓▓▓▓▓▓▓█           █▓▓▓▓▓▓▓▓▓▓▓▓▓█
       █▓▓▓▓▓▓▓█       █▓▓▓▓▓▓▓▓▓▓▓▓█           █▓▓▓▓▓▓▓▓▓▓▓█
        █▓▓▓▓▓▓▓█     █▓▓▓▓▓▓█ █▓▓▓▓▓█           █▓▓▓▓▓▓▓▓▓█
         █▓▓▓▓▓▓▓█   █▓▓▓▓▓▓▓█  █▓▓▓▓▓█           █▓▓▓▓▓▓▓█
          █▓▓▓▓▓▓█  █▓▓▓▓▓▓▓█    █▓▓▓▓▓█         █▓▓▓▓▓▓▓█
           █▓▓▓▓█  █▓▓▓▓▓▓▓█      █▓▓▓▓▓█       █▓▓▓▓▓▓▓█
            █▓▓█  █▓▓▓▓▓▓▓█  █████▓▓▓▓▓▓▓█     █▓▓▓▓▓▓▓█
             ██  █▓▓▓▓▓▓▓█  █▓▓▓▓▓▓▓▓▓▓▓▓▓█   █▓▓▓▓▓▓▓█
                █▓▓▓▓▓▓▓█  █▓▓▓▓▓▓▓▓▓▓▓▓▓█   █▓▓▓▓▓▓▓█
               █▓▓▓▓▓▓▓█   ██████████████   █▓▓▓▓▓▓▓█
              █▓▓▓▓▓▓▓█                    █▓▓▓▓▓▓▓█
             █▓▓▓▓▓▓▓█                    █▓▓▓▓▓▓▓█
            █▓▓▓▓▓▓▓█                    █▓▓▓▓▓▓▓█
           █████████                    █████████
"#;

mod art;
mod brand;
mod browser;
mod builder;
mod components;
mod editor;
mod effects;
mod history;
mod launch;
mod launcher;
mod project;
mod recovery;
mod rules;
mod signal;
mod studio;
mod tiles;
mod viewport;
use graphics::Camera;
const SIZE: Vec2 = Vec2::new(WIDTH, HEIGHT);
use eframe::egui::{self, Color32 as C, Vec2 as Size};
use glam::Vec2;
use rodio::{OutputStream, OutputStreamHandle, Source};
use std::time::Duration;
use vay_engine::*;

const BOARD: &str = include_str!("../assets/board.json");
const SCRIPT: &str = include_str!("../assets/launch.lua");
const LOCAL: &str = "scene.local.json";
const MINT: C = C::from_rgb(73, 242, 199);
const GOLD: C = C::from_rgb(255, 188, 83);
const INK: C = C::from_rgb(10, 16, 30);

struct DropLab {
    preview: viewport::Preview,
    studio: studio::Studio,
    recovery: recovery::Recovery,
    workspace: project::Workspace,
    editor: editor::Editor,
    browser: browser::Browser,
    art: Option<art::Art>,
    history: history::History,
    camera: Camera,
    scene: Scene,
    sim: Simulation,
    watch: launch::Watch,
    launch: mlua::Function,
    _lua: mlua::Lua,
    audio: Option<(OutputStream, OutputStreamHandle)>,
    sound: bool,
    edit: bool,
    paused: bool,
    score: u32,
    shots: u32,
    score_flash: f32,
    status: String,
}
fn points(x: f32) -> u32 {
    [10, 25, 100, 25, 10][((x / WIDTH * 5.) as usize).min(4)]
}
impl DropLab {
    fn new() -> Self {
        Self::with_audio(OutputStream::try_default().ok())
    }
    fn with_audio(audio: Option<(OutputStream, OutputStreamHandle)>) -> Self {
        let scene = Scene::parse(BOARD).unwrap();
        let lua = mlua::Lua::new();
        let launch = lua.load(SCRIPT).eval().unwrap();
        Self {
            workspace: Default::default(),
            preview: Default::default(),
            studio: Default::default(),
            recovery: Default::default(),
            editor: Default::default(),
            browser: browser::Browser::from_board(BOARD),
            art: None,
            history: Default::default(),
            camera: Camera::fit(SIZE),
            sim: Simulation::new(&scene),
            scene,
            watch: Default::default(),
            launch,
            _lua: lua,
            audio,
            sound: true,
            edit: false,
            paused: false,
            score: 0,
            shots: 0,
            score_flash: 0.,
            status: String::new(),
        }
    }
    fn reset(&mut self) {
        self.sim = Simulation::new(&self.scene);
        self.score = 0;
        self.shots = 0;
        self.score_flash = 0.;
        self.paused = false;
    }
    fn tone(&self, hz: f32, scoring: bool) {
        if self.sound {
            if let Some((_, handle)) = &self.audio {
                let wave = rodio::source::SineWave::new(hz)
                    .take_duration(Duration::from_millis(105))
                    .fade_in(Duration::from_millis(6))
                    .amplify(0.075 * self.browser.style.effects.gain(scoring));
                let _ = handle.play_raw(wave);
            }
        }
    }
    fn fire(&mut self, x: f32) {
        match launch::sample(&self.browser.style.curve, x)
            .map(Ok)
            .unwrap_or_else(|| self.launch.call::<f32>(x))
        {
            Ok(v) if self.sim.launch(x, v) => {
                self.shots += 1;
                self.tone(330., false);
            }
            Ok(_) => self.status = "Launch rejected. Check velocity or ball limit.".into(),
            Err(e) => self.status = e.to_string(),
        }
    }
    fn json(&self) -> String {
        let mut data = serde_json::to_value(&self.scene).unwrap();
        data["style"] = serde_json::to_value(&self.browser.style).unwrap();
        serde_json::to_string_pretty(&data).unwrap()
    }
    fn load(&mut self) {
        match std::fs::read_to_string(LOCAL)
            .map_err(|e| e.to_string())
            .and_then(|s| Ok((Scene::parse(&s)?, browser::Style::load(&s)?)))
        {
            Ok((s, style)) => {
                self.watch = Default::default();
                self.browser.style = style;
                self.scene = s;
                self.history = Default::default();
                self.editor.clear();
                self.reset();
                self.status = "Loaded local scene".into()
            }
            Err(e) => self.status = e,
        }
    }
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(16.);
        ui.colored_label(MINT, "BOARD");
        ui.heading("Drop Lab");
        ui.add_space(8.);
        if ui.button("Browse sprites…").clicked() {
            self.browser.open = true;
        }
        ui.label("SCORE");
        ui.label(
            egui::RichText::new(format!("{:06}", self.score))
                .size(32.)
                .monospace()
                .color(GOLD),
        );
        ui.label(format!(
            "{} drops    {} in play",
            self.shots,
            self.sim.active()
        ));
        ui.add_space(12.);
        ui.separator();
        ui.horizontal(|ui| {
            if ui.selectable_label(!self.edit, "Play").clicked() {
                self.edit = false;
                self.editor.clear();
            }
            if ui.selectable_label(self.edit, "Edit pegs").clicked() {
                self.edit = true;
            }
        });
        ui.label(if self.edit {
            "Click to select or add. Drag to move. Apply inspector edits before saving. Changes reset the round."
        } else {
            "Click to drop a ball. Aim for the gold lane. Space pauses. R resets."
        });
        if self.edit {
            self.hierarchy(ui);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.history.can_undo(), egui::Button::new("Undo"))
                    .clicked()
                {
                    self.history.undo(&mut self.scene.pegs);
                    self.editor.clear();
                    self.reset();
                }
                if ui
                    .add_enabled(self.history.can_redo(), egui::Button::new("Redo"))
                    .clicked()
                {
                    self.history.redo(&mut self.scene.pegs);
                    self.editor.clear();
                    self.reset();
                }
            });
        }
        ui.add_space(10.);
        ui.horizontal(|ui| {
            ui.label("Camera");
            if ui.button("Fit").clicked() {
                self.camera = Camera::fit(SIZE);
            }
        });
        ui.add(egui::Slider::new(&mut self.camera.zoom, 1.0..=4.).suffix("×"));
        if self.camera.zoom > 1. {
            ui.small("Right-drag to pan");
        }
        ui.add_space(10.);
        ui.label("Gravity");
        if ui
            .add(egui::Slider::new(&mut self.scene.gravity, 1.0..=36.))
            .changed()
        {
            self.sim.gravity = self.scene.gravity;
        }
        ui.label("Bounce • resets round");
        if ui
            .add(egui::Slider::new(&mut self.scene.bounce, 0.0..=1.))
            .changed()
        {
            self.reset();
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.edit,
                    egui::Button::new(if self.paused { "Resume" } else { "Pause" }),
                )
                .clicked()
            {
                self.paused = !self.paused;
            }
            if ui.button("Reset").clicked() {
                self.reset();
            }
        });
        ui.add_space(8.);
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.editor.pending(&self.scene),
                    egui::Button::new("Save scene"),
                )
                .on_disabled_hover_text("Apply or revert the inspector changes first")
                .clicked()
            {
                self.status = match std::fs::write(LOCAL, self.json()) {
                    Ok(_) => "Saved scene.local.json".into(),
                    Err(e) => e.to_string(),
                };
            }
            if ui.button("Load").clicked() {
                self.load();
            }
        });
        if ui.button("Restore factory board").clicked() {
            self.scene = Scene::parse(BOARD).unwrap();
            self.watch = Default::default();
            self.browser.style = browser::Style::load(BOARD).unwrap();
            self.history = Default::default();
            self.editor.clear();
            self.reset();
            self.status.clear();
        }
        if self.audio.is_some() {
            ui.checkbox(&mut self.sound, "Sound");
        } else {
            ui.label("Audio unavailable");
        }
        self.effects_panel(ui);
        self.watch.panel(ui, &mut self.browser.style.curve);
        ui.label(&self.status);
    }
    fn board(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let k = (avail.x / WIDTH).min(avail.y / HEIGHT);
        if k < 1. {
            return;
        }
        let rect =
            egui::Rect::from_center_size(ui.max_rect().center(), Size::new(WIDTH, HEIGHT) * k);
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        let scale = k;
        let k = scale * self.camera.zoom;
        if response.dragged_by(egui::PointerButton::Secondary) {
            let delta = response.drag_delta();
            self.camera.center -= Vec2::new(delta.x, delta.y) / k;
        }
        self.camera.constrain(SIZE);
        let camera = self.camera;
        let pos = |x: f32, y: f32| camera.screen(Vec2::new(x, y), rect.center(), scale);
        let paint = ui.painter_at(rect);

        paint.rect_filled(rect, 8., INK);
        let grid = if self.edit { self.editor.grid() } else { 2 };
        for i in 1..16 * grid {
            for j in 1..9 * grid {
                paint.circle_filled(
                    pos(i as f32 / grid as f32, j as f32 / grid as f32),
                    1.,
                    C::from_rgb(38, 50, 70),
                );
            }
        }
        for i in 0..5 {
            let x = (i as f32 + 0.5) * WIDTH / 5.;
            let color = if i == 2 { GOLD } else { MINT };
            paint.rect_filled(
                egui::Rect::from_center_size(pos(x, 8.65), Size::new(3.09, 0.63) * k),
                4.,
                color.gamma_multiply(0.16),
            );
            paint.text(
                pos(x, 8.65),
                egui::Align2::CENTER_CENTER,
                points(x).to_string(),
                egui::FontId::monospace(0.32 * k),
                color,
            );
        }
        if self.edit {
            self.handle_board(&response, rect, scale);
        } else if let Some(mouse) = response.hover_pos() {
            let x = camera
                .world(mouse, rect.center(), scale)
                .x
                .clamp(BALL, WIDTH - BALL);
            paint.line_segment([pos(x, 0.), pos(x, HEIGHT)], (1., GOLD));
            paint.circle_filled(pos(x, 0.35), BALL * k, GOLD);
            if response.clicked() && !self.paused {
                self.fire(x);
            }
        }
        self.browser.ensure(ui.ctx());
        self.sim.draw(|d, mobile| {
            let c = pos(d.center.x, d.center.y);
            let r = k * d.radius;
            let color = if mobile { GOLD } else { MINT };
            paint.circle_filled(c + Size::new(0., r * 0.32), r, C::BLACK);
            paint.circle_filled(c, r * 1.55, color.gamma_multiply(0.09));
            let sprite = self.browser.strip(mobile);
            sprite.draw_rotated(
                &paint,
                egui::Rect::from_center_size(c, Size::splat(2. * r)),
                self.browser.frame(sprite.frames()),
                d.radians,
            );
        });
        if self.edit {
            self.overlay(&paint, rect, scale);
        }
        for s in &self.sim.sparks {
            paint.circle_filled(
                pos(s.position.x, s.position.y),
                k * s.settings.size * s.remaining / s.settings.life,
                C::from_rgb(
                    s.settings.color[0],
                    s.settings.color[1],
                    s.settings.color[2],
                ),
            );
        }
        if self.paused && !self.edit {
            paint.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "PAUSED",
                egui::FontId::monospace(28.),
                C::WHITE,
            );
        }
    }
}
impl eframe::App for DropLab {
    fn on_exit(&mut self) {
        self.checkpoint();
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.workspace.player && self.preview.show(ctx, frame) {
            return;
        }
        if !self.workspace.player {
            self.watch.poll(ctx, &mut self.browser.style.curve);
        }
        if self.workspace.start {
            self.launcher(ctx);
            return;
        }
        self.monitor(ctx);
        self.projects(ctx);
        self.dock(ctx, frame.info().cpu_usage);
        if let Some(b) = &mut self.workspace.builder {
            b.show(ctx, self.workspace.player, self.workspace.open);
            return;
        }
        if let Some(signal) = &mut self.workspace.signal {
            signal.show(ctx, self.workspace.player, self.workspace.open);
            return;
        }
        if !self.workspace.open
            && !ctx.wants_keyboard_input()
            && ctx.input(|i| i.key_pressed(egui::Key::R))
        {
            self.reset();
        }
        if !self.workspace.open && !self.edit && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.paused = !self.paused;
        }
        self.sim.burst = self.browser.style.effects.burst;
        if (self.edit || self.paused) && !self.sim.sparks.is_empty() {
            self.sim.age_sparks(ctx.input(|i| i.unstable_dt.min(0.1)));
            ctx.request_repaint();
        }
        if !self.workspace.open && !self.paused && !self.edit {
            self.score_flash = (self.score_flash - ctx.input(|i| i.unstable_dt)).max(0.);
            for x in self.sim.advance(ctx.input(|i| i.unstable_dt)) {
                let n = points(x);
                self.score += n;
                self.score_flash = 0.45;
                self.tone(490. + n as f32 * 4., true);
            }
            if self.sim.active() > 0 || !self.sim.sparks.is_empty() || self.score_flash > 0. {
                ctx.request_repaint();
            }
        }
        self.browser
            .transition(self.sim.active() > 0, self.score_flash > 0.);
        self.browser
            .tick(ctx, !self.paused && !self.edit, self.sim.active() > 0);
        if self.workspace.player {
            egui::TopBottomPanel::top("score").show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(MINT, "DROP LAB");
                    ui.strong(format!("Score {}   /   {} drops", self.score, self.shots));
                    ui.label("Click to drop   •   Space to pause   •   R to restart");
                    ui.checkbox(&mut self.sound, "Sound");
                });
            });
            egui::CentralPanel::default().show(ctx, |ui| self.board(ui));
            if self.sim.active() > 0 && !self.paused {
                ctx.request_repaint();
            }
            return;
        }
        self.browser.window(ctx);
        egui::SidePanel::left("tools")
            .default_width(212.)
            .width_range(200.0..=320.)
            .resizable(true)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.sidebar(ui));
            });
        if self.edit {
            egui::SidePanel::right("scene")
                .default_width(222.)
                .width_range(205.0..=320.)
                .resizable(true)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("inspector")
                        .show(ui, |ui| self.inspector(ui));
                });
        }
        egui::CentralPanel::default().show(ctx, |ui| self.board(ui));
        // A click may spawn the first body after the update phase.
        if !self.workspace.open && !self.paused && !self.edit && self.sim.active() > 0 {
            ctx.request_repaint();
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let exe = std::env::current_exe()?;
    let player = exe.file_stem().is_some_and(|s| s == "vay-player");
    let arg = std::env::args().nth(1);
    if !player && arg.as_deref() == Some("--banner") {
        brand::print(true)?;
        return Ok(());
    }
    if !player && arg.is_none() {
        // A closed output stream should never prevent the editor from opening.
        let _ = brand::print(false);
    }
    let mut game = None;
    if !player && arg.as_deref() == Some("--self-test") {
        project::Project::copper().playable()?;
        viewport::check_instances()?;
        let ctx = egui::Context::default();
        let mut app = DropLab::with_audio(None);
        let frame = ctx.run(Default::default(), |ctx| app.launcher(ctx));
        if ctx
            .tessellate(frame.shapes, frame.pixels_per_point)
            .is_empty()
        {
            return Err("Launcher produced no drawing commands".into());
        }
        app.fire(8.);
        if app.sim.active() != 1 {
            return Err("Launch test failed".into());
        }
        eframe::icon_data::from_png_bytes(art::LOGO)?;
        return Ok(());
    }
    if player {
        let dir = exe.parent().ok_or("Player directory missing")?;
        std::env::set_current_dir(dir)?;
        let p = project::Project::read(&dir.join("game.json"))?;
        p.playable()?;
        if arg.as_deref() == Some("--check-game") {
            return Ok(());
        }
        game = Some(p);
    } else if matches!(arg.as_deref(), Some("--export-sample" | "--export-copper")) {
        let root = std::env::args_os()
            .nth(2)
            .ok_or("Provide an output directory")?;
        let (p, name) = if arg.as_deref() == Some("--export-copper") {
            (project::Project::copper(), "CopperCrossing")
        } else {
            (project::Project::sample(), "SignalRun")
        };
        p.export(
            std::path::Path::new(&root),
            name,
            std::path::Path::new("sprites"),
            &exe,
        )?;
        return Ok(());
    }
    let opts = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_icon(eframe::icon_data::from_png_bytes(art::LOGO).expect("embedded logo"))
            .with_inner_size([1160., 620.])
            .with_min_inner_size([700., 420.]),
        ..Default::default()
    };
    eframe::run_native(
        if player { "VAY Player" } else { "VAY Engine" },
        opts,
        Box::new(move |cc| {
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = C::from_rgb(18, 26, 41);
            visuals.window_fill = C::from_rgb(21, 32, 49);
            visuals.extreme_bg_color = INK;
            visuals.widgets.inactive.bg_fill = C::from_rgb(39, 53, 75);
            visuals.widgets.hovered.bg_fill = C::from_rgb(48, 79, 94);
            visuals.selection.bg_fill = C::from_rgb(23, 88, 84);
            visuals.selection.stroke = egui::Stroke::new(1_f32, MINT);
            cc.egui_ctx.set_visuals(visuals);
            cc.egui_ctx.style_mut(|s| {
                s.spacing.item_spacing = egui::vec2(7., 6.);
                s.spacing.button_padding = egui::vec2(8., 5.);
                s.spacing.slider_width = 92.;
                s.spacing.interact_size.y = 23.;
            });
            let mut app = DropLab::new();
            if let Some(p) = game {
                app.workspace.player = true;
                app.switch_project(p);
            } else {
                app.studio.init();
                app.recovery.scan();
                app.workspace.start = true;
                app.workspace.refresh();
            }
            Ok(Box::new(app))
        }),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn headless_editor_draws_meshes() {
        let ctx = egui::Context::default();
        let mut app = DropLab::with_audio(None);
        app.fire(8.);
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Size::new(1160., 620.),
                )),
                ..Default::default()
            },
            |ctx| {
                app.projects(ctx);
                egui::SidePanel::left("tools").show(ctx, |ui| app.sidebar(ui));
                egui::CentralPanel::default().show(ctx, |ui| app.board(ui));
            },
        );
        let primitives = ctx.tessellate(out.shapes, out.pixels_per_point);
        let art = app.art.as_ref().unwrap();
        for texture in [
            &art.logo,
            &app.browser.strip(true).sprite,
            &app.browser.strip(false).sprite,
        ] {
            assert!(primitives.iter().any(|item|matches!(&item.primitive,egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id==texture.0.id() && !mesh.indices.is_empty())));
        }
    }
    #[test]
    fn scripted_drop_and_reset() {
        let mut app = DropLab::with_audio(None);
        app.fire(8.);
        assert_eq!(app.shots, 1);
        let mut exits = vec![];
        for _ in 0..1200 {
            exits.extend(app.sim.advance(DT));
        }
        assert_eq!(exits.len(), 1);
        app.reset();
        assert_eq!(app.shots, 0);
        assert_eq!(app.sim.active(), 0);
    }
    #[test]
    fn symmetric_scoring() {
        assert_eq!([1., 4., 8., 12., 15.].map(points), [10, 25, 100, 25, 10]);
    }
}
