use super::*;
fn color(c: [u8; 3]) -> C {
    C::from_rgb(c[0], c[1], c[2])
}
impl Builder {
    pub fn shelf(&mut self, ui: &mut egui::Ui) {
        self.textures.ensure(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            ui.label("Drop PNGs here. Select an object and click a texture.");
            if ui.button("Refresh").clicked() {
                self.textures
                    .refresh(ui.ctx(), std::path::Path::new("sprites"));
            }
        });
        let mut asset = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Solid color").clicked() {
                asset = Some(String::new())
            }
            for name in self.textures.png_names() {
                if ui.button(name).clicked() {
                    asset = Some(name.to_string())
                }
            }
        });
        if let Some(name) = asset {
            if let Some(i) = self.selected.filter(|_| self.run.is_none()) {
                let mut next = self.level.clone();
                next.nodes[i].sprite = name;
                self.commit(next);
            } else {
                ui.colored_label(GOLD, "Select an object in edit mode first.");
            }
        }
    }
    pub fn prefab(&self) -> Option<Node> {
        if self.run.is_some() {
            return None;
        }
        let i = self.selected?;
        let mut node = self.level.nodes[i].clone();
        node.local = self.level.world(i).to_array();
        node.parent = None;
        Some(node)
    }
    pub fn place(&mut self, mut node: Node) -> Result<(), String> {
        if self.run.is_some() {
            return Err("Stop play mode first".into());
        }
        node.parent = None;
        let center = Vec2::new(self.center(), 4.5);
        node.local = center.to_array();
        let occupied: Vec<_> = self
            .level
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (self.level.world(i), n.half()))
            .collect();
        for row in [0., -1., 1., -2., 2., -3., 3.] {
            let free = [0., 1., -1., 2., -2., 3., -3., 4., -4., 5., -5., 6., -6.]
                .into_iter()
                .map(|x| center + Vec2::new(x, row))
                .find(|p| {
                    occupied
                        .iter()
                        .all(|(at, half)| !overlap(*p, *at, *half + node.half() + 0.1))
                });
            if let Some(p) = free {
                node.local = p.to_array();
                break;
            }
        }
        let mut l = self.level.clone();
        l.nodes.push(node);
        l.validate()?;
        self.commit(l);
        self.selected = Some(self.level.nodes.len() - 1);
        Ok(())
    }
    fn tree(&mut self, ui: &mut egui::Ui, parent: Option<usize>, depth: usize) {
        for i in 0..self.level.nodes.len() {
            if self.level.nodes[i].parent != parent {
                continue;
            }
            ui.horizontal(|ui| {
                ui.add_space(depth.min(7) as f32 * 12.);
                let n = &self.level.nodes[i];
                if ui
                    .selectable_label(self.selected == Some(i), format!("{}  {}", i + 1, n.name))
                    .clicked()
                {
                    self.selected = Some(i);
                    self.camera = self.level.world(i).x;
                }
            });
            self.tree(ui, Some(i), depth + 1);
        }
    }
    fn hierarchy(&mut self, ui: &mut egui::Ui) {
        ui.colored_label(MINT, "ADD OBJECT");
        ui.horizontal_wrapped(|ui| {
            for kind in [Player, Block, Pickup, Hazard, Exit, Art] {
                if ui.button(format!("+ {kind:?}")).clicked() {
                    if let Err(e) = self.place(Node::new(kind, Vec2::ZERO)) {
                        self.notice = e;
                    }
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("Hierarchy");
            if ui
                .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
                .clicked()
            {
                self.undo();
            }
            if ui
                .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo"))
                .clicked()
            {
                self.redo();
            }
        });
        if ui
            .selectable_label(self.selected.is_none(), "Scene settings and HUD")
            .clicked()
        {
            self.selected = None;
        }
        self.tree(ui, None, 0);
        ui.separator();
        ui.small("Drag to move. Click empty space for scene settings.");
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        let mut l = self.level.clone();
        ui.colored_label(MINT, "SCENE");
        ui.add(egui::TextEdit::singleline(&mut l.title).char_limit(60));
        ui.add(egui::Slider::new(&mut l.width, 16.0..=128.).text("Width"));
        ui.checkbox(&mut l.follow, "Follow player");
        ui.add(egui::Slider::new(&mut l.speed, 1.0..=10.).text("Speed"));
        ui.add(egui::Slider::new(&mut l.gravity, 0.0..=50.).text("Gravity"));
        if l.gravity > 0. {
            ui.add(egui::Slider::new(&mut l.jump, 1.0..=16.).text("Jump"));
        } else {
            ui.small("Zero gravity enables top-down movement.");
        }
        ui.collapsing("Layer names", |ui| {
            for layer in &mut l.layers {
                ui.add(egui::TextEdit::singleline(layer).char_limit(20));
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("HUD designer");
            if ui
                .add_enabled(l.hud.len() < 16, egui::Button::new("+ Text"))
                .clicked()
            {
                let mut h = Label::default();
                h.anchor[1] += 0.05 * l.hud.len() as f32;
                l.hud.push(h);
            }
        });
        ui.small("Use {score}, {total}, {time}, {points} or {scene}.");
        let mut remove = None;
        for (i, h) in l.hud.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.add(egui::TextEdit::singleline(&mut h.text).char_limit(120));
                ui.add(egui::Slider::new(&mut h.anchor[0], 0.0..=1.).text("X"));
                ui.add(egui::Slider::new(&mut h.anchor[1], 0.0..=1.).text("Y"));
                ui.add(egui::Slider::new(&mut h.size, 0.15..=1.).text("Size"));
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgb(&mut h.color);
                    if ui.button("Remove").clicked() {
                        remove = Some(i);
                    }
                });
                ui.separator();
            });
        }
        if let Some(i) = remove {
            l.hud.remove(i);
        }
        self.commit(l);
    }
    fn inspector(&mut self, ui: &mut egui::Ui) {
        let Some(i) = self.selected else {
            self.settings(ui);
            return;
        };
        let mut l = self.level.clone();
        ui.colored_label(MINT, "INSPECTOR");
        let n = &mut l.nodes[i];
        ui.add(egui::TextEdit::singleline(&mut n.name).char_limit(40));
        ui.horizontal(|ui| {
            ui.strong(format!("{:?}", n.kind));
            ui.color_edit_button_srgb(&mut n.color);
        });
        if !n.sprite.is_empty() {
            ui.small(&n.sprite);
        }
        ui.label("Local position");
        ui.horizontal(|ui| {
            for (v, label) in n.local.iter_mut().zip(["X ", "Y "]) {
                ui.add(egui::DragValue::new(v).prefix(label).speed(0.04));
            }
        });
        ui.label("Size");
        ui.horizontal(|ui| {
            for (v, label) in n.size.iter_mut().zip(["W ", "H "]) {
                ui.add(
                    egui::DragValue::new(v)
                        .prefix(label)
                        .speed(0.04)
                        .range(0.1..=128.),
                );
            }
        });
        if n.kind != Art {
            let mut layer = n.layer;
            egui::ComboBox::from_label("Layer")
                .selected_text(&l.layers[layer as usize])
                .show_ui(ui, |ui| {
                    for (k, s) in l.layers.iter().enumerate() {
                        ui.selectable_value(&mut layer, k as u8, s);
                    }
                });
            n.layer = layer;
            ui.label("Collides with");
            for (k, name) in l.layers.iter().enumerate() {
                let mut on = n.mask & (1 << k) != 0;
                if ui.checkbox(&mut on, name).changed() {
                    n.mask ^= 1 << k;
                }
            }
        }
        if n.kind != Player {
            let mut parent = n.parent;
            egui::ComboBox::from_label("Parent")
                .selected_text(parent.map(|j| l.nodes[j].name.as_str()).unwrap_or("Root"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut parent, None, "Root");
                    for (j, p) in l.nodes.iter().enumerate() {
                        if !l.chain(j).unwrap().contains(&i) {
                            ui.selectable_value(
                                &mut parent,
                                Some(j),
                                format!("{}  {}", j + 1, p.name),
                            );
                        }
                    }
                });
            if l.nodes[i].parent != parent {
                if let Err(e) = l.parent(i, parent) {
                    self.notice = e;
                    return;
                }
            }
        }
        self.commit(l);
        if ui.button("Delete object").clicked() {
            let mut l = self.level.clone();
            l.delete(i);
            if self.commit(l) {
                self.selected = None;
            }
        }
    }
    fn canvas(&mut self, ui: &mut egui::Ui) {
        let k = (ui.available_width() / WIDTH).min(ui.available_height() / HEIGHT);
        if k <= 1. {
            return;
        }
        let rect =
            egui::Rect::from_center_size(ui.max_rect().center(), egui::vec2(WIDTH, HEIGHT) * k);
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        let paint = ui.painter_at(rect);
        let camera = Camera {
            zoom: 1.,
            center: Vec2::new(self.center(), 4.5),
        };
        let screen = |p| camera.screen(p, rect.center(), k);
        let world = |p| camera.world(p, rect.center(), k);
        paint.rect_filled(rect, 6., INK);
        for x in 0..=self.level.width as usize {
            let x = x as f32;
            if self.run.is_none() {
                paint.line_segment(
                    [screen(Vec2::new(x, 0.)), screen(Vec2::new(x, 9.))],
                    (1., C::from_rgb(28, 44, 65)),
                );
            } else {
                let h = 3.8 + (x * 2.7).sin() * 1.3;
                paint.rect_filled(
                    egui::Rect::from_two_pos(
                        screen(Vec2::new(x, h + 1.7)),
                        screen(Vec2::new(x + 0.92, 9.)),
                    ),
                    1.,
                    C::from_rgb(19, 31, 51),
                );
                for j in 0..3 {
                    paint.circle_filled(
                        screen(Vec2::new(x + 0.3, h + 2. + j as f32 * 0.5)),
                        k * 0.045,
                        C::from_rgb(67, 88, 119),
                    );
                }
            }
        }
        if self.run.is_none() {
            for y in 0..=9 {
                paint.line_segment(
                    [
                        screen(Vec2::new(0., y as f32)),
                        screen(Vec2::new(self.level.width, y as f32)),
                    ],
                    (1., C::from_rgb(28, 44, 65)),
                );
            }
            let pick = |at: Vec2| {
                (0..self.level.nodes.len()).rev().find(|&i| {
                    (self.level.world(i) - at)
                        .abs()
                        .cmple(self.level.nodes[i].half())
                        .all()
                })
            };
            if response.clicked() {
                self.selected = response.interact_pointer_pos().map(world).and_then(pick);
            }
            if response.drag_started_by(egui::PointerButton::Primary) {
                if let Some(pos) = ui.input(|i| i.pointer.press_origin()).map(world) {
                    self.selected = pick(pos);
                    if let Some(i) = self.selected {
                        self.drag = Some((self.level.clone(), self.level.world(i) - pos));
                    }
                }
            }
            if let (Some((_, offset)), Some(i), Some(mouse)) = (
                &self.drag,
                self.selected,
                ui.input(|i| i.pointer.latest_pos()),
            ) {
                let mut next = self.level.clone();
                let mut point = world(mouse) + *offset;
                if ui.input(|i| i.modifiers.shift) {
                    point = (point * 4.).round() / 4.;
                }
                next.set_world(i, point);
                if next.validate().is_ok() {
                    self.level = next;
                }
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                if let Some((old, _)) = self.drag.take() {
                    if old != self.level {
                        self.remember(old);
                    }
                }
            }
        }
        for (i, n) in self.level.nodes.iter().enumerate() {
            if self.run.as_ref().is_some_and(|r| r.taken[i]) {
                continue;
            }
            let p = self
                .run
                .as_ref()
                .map(|r| r.position(i))
                .unwrap_or_else(|| self.level.world(i));
            let c = screen(p);
            let r = egui::Rect::from_center_size(c, egui::vec2(n.size[0], n.size[1]) * k);
            if !r.intersects(rect) {
                continue;
            }
            let tint = color(n.color);
            if let Some(sprite) = self.textures.terrain(&n.sprite) {
                sprite.draw(&paint, r, 0);
            } else {
                match n.kind {
                    Pickup => {
                        paint.circle_filled(
                            c,
                            r.width().min(r.height()) * 0.82,
                            tint.gamma_multiply(0.16),
                        );
                        paint.rect_filled(r, 4., tint);
                        paint.rect_filled(r.shrink(r.width().min(r.height()) * 0.26), 2., INK);
                    }
                    Exit => {
                        paint.rect_filled(r, 5., tint.gamma_multiply(0.2));
                        paint.rect_stroke(r, 5., (3., tint), egui::StrokeKind::Inside);
                    }
                    Block => {
                        paint.rect_filled(r, 2., tint);
                        paint.line_segment([r.left_top(), r.right_top()], (2., MINT));
                    }
                    Hazard => {
                        paint.rect_filled(r, 3., tint);
                        paint.line_segment([r.left_bottom(), r.right_top()], (2., INK));
                    }
                    _ => {
                        paint.rect_filled(r, 4., tint);
                    }
                }
            }
            if self.run.is_none() && self.selected == Some(i) {
                paint.rect_stroke(r.expand(3.), 3., (2., GOLD), egui::StrokeKind::Outside);
            }
        }
        let score = self.run.as_ref().map_or(0, Run::score);
        let total = self.level.nodes.iter().filter(|n| n.kind == Pickup).count();
        let time = self.run.as_ref().map_or(0., |r| r.time);
        for h in &self.level.hud {
            let text = h
                .text
                .replace("{score}", &score.to_string())
                .replace("{points}", &self.rules.score.to_string())
                .replace("{scene}", &(self.index + 1).to_string())
                .replace("{total}", &total.to_string())
                .replace("{time}", &format!("{time:.1}"));
            let font = egui::FontId::proportional((h.size * k).max(9.));
            let galley = paint.layout(text, font, color(h.color), rect.width());
            paint.galley(
                rect.min + (rect.size() - galley.size()) * egui::vec2(h.anchor[0], h.anchor[1]),
                galley,
                C::WHITE,
            );
        }
        if let Some(r) = &self.run {
            let message = match r.status {
                Outcome::Won if self.index < self.others.len() => "Scene complete  /  Next scene…",
                Outcome::Won => "Level complete  /  R to replay",
                Outcome::Lost => "Try again  /  R to restart",
                _ if self.paused => "Paused",
                _ => "",
            };
            if !message.is_empty() {
                paint.rect_filled(rect, 6., C::from_black_alpha(155));
                paint.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    message,
                    egui::FontId::proportional((k * 0.51).clamp(12., 30.)),
                    C::WHITE,
                );
            }
        }
    }
    pub fn show(&mut self, ctx: &egui::Context, player: bool, blocked: bool) {
        self.textures.ensure(ctx);
        if !player && self.rules.window(ctx) && self.run.is_some() {
            self.play();
        }
        let blocked = blocked || self.rules.editing();
        egui::TopBottomPanel::top("level controls").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    MINT,
                    format!(
                        "{:02} / {:02}    {}",
                        self.index + 1,
                        self.others.len() + 1,
                        self.level.title
                    ),
                );
                self.rules.controls(ui, player);
                if !player
                    && ui
                        .button(if self.run.is_some() { "Stop" } else { "Play" })
                        .clicked()
                {
                    if self.run.is_some() {
                        self.run = None;
                        self.paused = false;
                    } else {
                        self.play();
                    }
                }
                if self.run.is_some() {
                    if ui
                        .button(if self.paused { "Resume" } else { "Pause" })
                        .clicked()
                    {
                        self.paused = !self.paused
                    }
                    if ui.button("Restart").clicked() {
                        self.play();
                    }
                    ui.weak(if self.level.gravity > 0. {
                        "A / D or arrows   ·   Space to jump   ·   R to retry"
                    } else {
                        "WASD or arrows   ·   R to retry"
                    });
                } else if self.level.width > 16. {
                    ui.add(
                        egui::Slider::new(&mut self.camera, 8.0..=self.level.width - 8.)
                            .text("View"),
                    );
                }
                if !self.notice.is_empty() {
                    ui.colored_label(GOLD, &self.notice);
                }
            });
        });
        if self.run.is_none() && !player {
            egui::TopBottomPanel::top("scenes").show(ctx, |ui| self.scene_bar(ui));
            egui::SidePanel::left("builder hierarchy")
                .default_width(204.)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.hierarchy(ui));
                });
            egui::SidePanel::right("builder inspector")
                .default_width(230.)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.inspector(ui));
                });
        }
        if !blocked && !ctx.wants_keyboard_input() {
            if let Some(r) = &mut self.run {
                let (input, jump, reset, dt) = ctx.input(|i| {
                    use egui::Key::*;
                    let held = |a, b| {
                        if i.key_down(a) || i.key_down(b) {
                            1.
                        } else {
                            0.
                        }
                    };
                    (
                        Vec2::new(
                            held(D, ArrowRight) - held(A, ArrowLeft),
                            held(S, ArrowDown) - held(W, ArrowUp),
                        ),
                        i.key_pressed(Space),
                        i.key_pressed(R),
                        i.unstable_dt,
                    )
                });
                if reset {
                    self.delay = 0.;
                    self.rules.restart();
                    *r = Run::new(&self.level).unwrap();
                    self.paused = false;
                }
                if !self.paused && r.status == Outcome::Running {
                    r.update(&self.level, input, jump, dt, &mut self.rules);
                    ctx.request_repaint();
                }
            }
        }
        if !blocked
            && self.run.as_ref().is_some_and(|r| r.status == Outcome::Won)
            && self.index < self.others.len()
            && !self.paused
        {
            self.advance_scene(ctx.input(|i| i.unstable_dt));
            ctx.request_repaint();
        }
        egui::CentralPanel::default().show(ctx, |ui| self.canvas(ui));
    }
}
