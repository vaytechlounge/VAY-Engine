use super::*;
use std::path::PathBuf;

fn launcher_empty_message(is_empty: bool, matches: usize) -> Option<&'static str> {
    if is_empty {
        Some("No saved snapshots in projects/")
    } else if matches == 0 {
        Some("No projects match your search")
    } else {
        None
    }
}

impl DropLab {
    pub fn launcher(&mut self, ctx: &egui::Context) {
        let mut choice = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(INK).inner_margin(24.))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let art = self.art.get_or_insert_with(|| art::Art::new(ctx));
                    let height = (ui.available_width() * 0.14).clamp(90., 124.);
                    let (rect, _) = ui.allocate_exact_size(
                        Size::new(ui.available_width(), height + 24.),
                        egui::Sense::hover(),
                    );
                    let paint = ui.painter_at(rect);
                    paint.rect_filled(rect, 8., C::from_rgb(5, 9, 15));
                    let logo = egui::Rect::from_min_size(
                        rect.min + egui::vec2(18., 12.),
                        Size::new(height * brand::ASPECT, height),
                    );
                    paint.image(
                        art.engraving.id(),
                        logo,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                        C::WHITE,
                    );
                    let x = logo.right() + 26.;
                    let mid = rect.center().y;
                    paint.line_segment(
                        [egui::pos2(x, mid - 32.), egui::pos2(x, mid + 32.)],
                        (1., C::from_rgb(49, 69, 80)),
                    );
                    for (y, txt, font, color) in [
                        (
                            -25.,
                            "[ VAY STUDIOS ]".to_string(),
                            egui::FontId::monospace(12.),
                            C::from_rgb(215, 135, 95),
                        ),
                        (
                            0.,
                            format!("VAY Engine  v{}", brand::VERSION),
                            egui::FontId::monospace(22.),
                            C::WHITE,
                        ),
                        (
                            26.,
                            "$ select project _".to_string(),
                            egui::FontId::monospace(14.),
                            C::from_rgb(95, 175, 175),
                        ),
                    ] {
                        paint.text(
                            egui::pos2(x + 22., mid + y),
                            egui::Align2::LEFT_CENTER,
                            txt,
                            font,
                            color,
                        );
                    }
                    ui.add_space(14.);
                    let gap = ui.spacing().item_spacing.x;
                    let w = (ui.available_width() - gap) * 0.5;
                    for row in 0..2 {
                        ui.horizontal(|ui| {
                            for col in 0..2 {
                                let slot = row * 2 + col;
                                let (title, subtitle, accent) = match slot {
                                    0 => ("Blank 2D", "New scene  /  top-down or platformer", MINT),
                                    1 => (
                                        "Copper Crossing",
                                        "Platformer  /  camera and collisions",
                                        GOLD,
                                    ),
                                    2 => (
                                        "Drop Lab",
                                        "Physics  /  sprites and particles",
                                        C::from_rgb(129, 185, 255),
                                    ),
                                    _ => (
                                        "Signal Run",
                                        "Tilemap  /  lighting and Lua",
                                        C::from_rgb(245, 142, 162),
                                    ),
                                };
                                let (rect, response) = ui
                                    .allocate_exact_size(Size::new(w, 117.), egui::Sense::click());
                                let paint = ui.painter_at(rect);
                                let hot = response.hovered() || response.has_focus();
                                paint.rect_filled(
                                    rect,
                                    9.,
                                    if hot {
                                        C::from_rgb(32, 53, 73)
                                    } else {
                                        C::from_rgb(21, 32, 49)
                                    },
                                );
                                paint.rect_stroke(
                                    rect,
                                    9.,
                                    (1., if hot { accent } else { C::from_rgb(41, 57, 80) }),
                                    egui::StrokeKind::Inside,
                                );
                                let point = |x, y| rect.min + egui::vec2(x, y);
                                match slot {
                                    0 => {
                                        for x in 0..7 {
                                            for y in 0..3 {
                                                paint.circle_filled(
                                                    point(
                                                        20. + x as f32 * 14.,
                                                        16. + y as f32 * 12.,
                                                    ),
                                                    1.5,
                                                    accent,
                                                );
                                            }
                                        }
                                        for d in [Size::X, Size::Y] {
                                            paint.line_segment(
                                                [
                                                    point(62., 28.) - d * 9.,
                                                    point(62., 28.) + d * 9.,
                                                ],
                                                (3., accent),
                                            );
                                        }
                                    }
                                    1 => {
                                        for (x, y) in [(17., 40.), (55., 32.), (93., 24.)] {
                                            paint.rect_filled(
                                                egui::Rect::from_min_size(
                                                    point(x, y),
                                                    egui::vec2(30., 5.),
                                                ),
                                                1.,
                                                accent,
                                            );
                                            paint.circle_stroke(
                                                point(x + 15., y - 10.),
                                                4.,
                                                (2., GOLD),
                                            );
                                        }
                                    }
                                    2 => {
                                        for j in 0..3 {
                                            for i in 0..5 {
                                                paint.circle_stroke(
                                                    point(
                                                        21. + i as f32 * 19. + (j % 2) as f32 * 9.,
                                                        14. + j as f32 * 14.,
                                                    ),
                                                    3.,
                                                    (1.5, accent),
                                                );
                                            }
                                        }
                                        paint.circle_filled(point(59., 27.), 5., GOLD);
                                    }
                                    _ => {
                                        let pts = vec![
                                            point(22., 30.),
                                            point(50., 15.),
                                            point(78., 40.),
                                            point(110., 20.),
                                        ];
                                        paint.line_segment([pts[0], pts[1]], (1., accent));
                                        paint.line_segment([pts[1], pts[2]], (1., accent));
                                        paint.line_segment([pts[2], pts[3]], (1., accent));
                                        for p in pts {
                                            paint.circle_filled(p, 5., accent);
                                        }
                                    }
                                }
                                paint.text(
                                    rect.right_top() + egui::vec2(-17., 16.),
                                    egui::Align2::RIGHT_TOP,
                                    format!("0{}", slot + 1),
                                    egui::FontId::monospace(13.),
                                    accent,
                                );
                                paint.text(
                                    point(17., 56.),
                                    egui::Align2::LEFT_TOP,
                                    title,
                                    egui::FontId::proportional(22.),
                                    C::WHITE,
                                );
                                paint.text(
                                    point(17., 87.),
                                    egui::Align2::LEFT_TOP,
                                    subtitle,
                                    egui::FontId::proportional(13.),
                                    accent,
                                );
                                if response
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    choice = Some(match slot {
                                        0 => project::Project::blank(),
                                        1 => project::Project::copper(),
                                        2 => project::Project::board(),
                                        _ => project::Project::sample(),
                                    });
                                }
                            }
                        });
                    }
                    ui.add_space(20.);
                    let changed = ui
                        .horizontal_wrapped(|ui| {
                            ui.heading("Saved projects");
                            if ui.button("Refresh").clicked() {
                                self.workspace.refresh();
                                self.recovery.scan();
                            }
                            ui.add(
                                egui::TextEdit::singleline(&mut self.workspace.filter)
                                    .desired_width(220.)
                                    .hint_text("Filter by name"),
                            )
                            .changed()
                        })
                        .inner;
                    ui.separator();
                    let mut open: Option<PathBuf> = self.recovery.menu(ui);
                    if let Some(path) = self.workspace.results(ui, changed) {
                        open = Some(path);
                    }
                    if let Some(p) = open {
                        match project::Project::read(&p) {
                            Ok(p) => choice = Some(p),
                            Err(e) => self.workspace.message = e,
                        }
                    }
                    ui.colored_label(GOLD, &self.workspace.message);
                });
            });
        if let Some(p) = choice {
            self.switch_project(p);
        }
    }
}
#[test]
fn launcher_renders_without_opening_a_game() {
    let ctx = egui::Context::default();
    let mut app = DropLab::with_audio(None);
    app.workspace.start = true;
    let out = ctx.run(Default::default(), |ctx| app.launcher(ctx));
    assert!(app.workspace.start);
    let id = app.art.as_ref().unwrap().engraving.id();
    assert!(ctx.tessellate(out.shapes,out.pixels_per_point).iter().any(|p|matches!(&p.primitive,egui::epaint::Primitive::Mesh(m) if m.texture_id==id&&!m.indices.is_empty())));
    app.switch_project(project::Project::sample());
    assert!(!app.workspace.start);
}

#[test]
fn launcher_distinguishes_empty_workspace_from_no_matches() {
    assert_eq!(
        launcher_empty_message(true, 0),
        Some("No saved snapshots in projects/")
    );
    assert_eq!(
        launcher_empty_message(false, 0),
        Some("No projects match your search")
    );
    assert_eq!(launcher_empty_message(false, 1), None);
}

#[test]
fn launcher_search_empty_state_is_rendered_and_clearable_in_a_small_window() {
    fn find_text(shape: &egui::epaint::Shape, text: &str) -> Option<egui::Pos2> {
        match shape {
            egui::epaint::Shape::Text(label) if label.galley.job.text == text => {
                Some(label.pos + label.galley.size() * 0.5)
            }
            egui::epaint::Shape::Vec(shapes) => {
                shapes.iter().find_map(|shape| find_text(shape, text))
            }
            _ => None,
        }
    }

    fn render(
        ctx: &egui::Context,
        app: &mut DropLab,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800., 600.),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.launcher(ctx),
        )
    }

    fn text_position(out: &egui::FullOutput, text: &str) -> Option<egui::Pos2> {
        out.shapes.iter().find_map(|clipped| {
            find_text(&clipped.shape, text).filter(|pos| clipped.clip_rect.contains(*pos))
        })
    }

    let ctx = egui::Context::default();
    let mut app = DropLab::with_audio(None);
    app.workspace.entries.clear();
    app.workspace.filter.clear();
    for (w, h) in [
        (700., 420.),
        (800., 600.),
        (1280., 720.),
        (1920., 1080.),
        (2560., 1440.),
    ] {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(w, h),
            )),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| app.launcher(ctx));
        for label in ["Blank 2D", "Drop Lab", "Signal Run", "Copper Crossing"] {
            assert!(text_position(&out, label).is_some(), "{label} at {w}");
        }
    }
    app.workspace.entries = (0..1000)
        .map(|i| PathBuf::from(format!("Scene {i}.json")))
        .collect();
    let page = render(&ctx, &mut app, vec![]);
    assert!(text_position(&page, "Scene 0").is_some());
    assert!(text_position(&page, "Scene 20").is_none());
    app.workspace.search.page = 49;
    let last = render(&ctx, &mut app, vec![]);
    assert!(text_position(&last, "Scene 980").is_some());
    app.workspace.entries.clear();
    let empty = render(&ctx, &mut app, vec![]);
    assert!(text_position(&empty, "No saved snapshots in projects/").is_some());
    assert!(text_position(&empty, "Clear search").is_none());

    app.workspace.entries = vec![PathBuf::from("Launcher Fixture.json")];
    app.workspace.filter = "fixture".into();
    let matching = render(&ctx, &mut app, vec![]);
    assert!(text_position(&matching, "Launcher Fixture").is_some());
    assert!(text_position(&matching, "No projects match your search").is_none());

    app.workspace.filter = "missing".into();
    let unmatched = render(&ctx, &mut app, vec![]);
    assert!(text_position(&unmatched, "No projects match your search").is_some());
    let clear = text_position(&unmatched, "Clear search").expect("clear-search button visible");

    render(
        &ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(clear),
            egui::Event::PointerButton {
                pos: clear,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    render(
        &ctx,
        &mut app,
        vec![egui::Event::PointerButton {
            pos: clear,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(app.workspace.filter.is_empty());
    let cleared = render(&ctx, &mut app, vec![]);
    assert!(text_position(&cleared, "No projects match your search").is_none());
    assert!(text_position(&cleared, "Launcher Fixture").is_some());
}

const PAGE: usize = 20;

impl project::Workspace {
    fn results(&mut self, ui: &mut egui::Ui, changed: bool) -> Option<PathBuf> {
        let now = ui.input(|i| i.time);
        let search = &mut self.search;
        if search.waiting(now, changed, self.filter.is_empty()) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(300));
            ui.weak("Filtering projects…");
            return None;
        }
        search.sync(&self.entries, &self.filter);
        let count = search.matches.len();
        if let Some(message) = launcher_empty_message(self.entries.is_empty(), count) {
            ui.horizontal_wrapped(|ui| {
                ui.weak(message);
                if self.entries.is_empty() {
                    ui.label("Choose Blank 2D above to start.");
                } else if ui.button("Clear search").clicked() {
                    self.filter.clear();
                    ui.ctx().request_repaint();
                }
            });
            return None;
        }
        if count > PAGE {
            let last = (count - 1) / PAGE;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(search.page > 0, egui::Button::new("Previous"))
                    .clicked()
                {
                    search.page -= 1;
                }
                if ui
                    .add_enabled(search.page < last, egui::Button::new("Next"))
                    .clicked()
                {
                    search.page += 1;
                }
                let page = search.page + 1;
                let pages = last + 1;
                ui.label(format!("Page {page} of {pages} · {count} projects"));
            });
        }
        for &index in search.matches.iter().skip(search.page * PAGE).take(PAGE) {
            let path = &self.entries[index];
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let text = egui::RichText::new(name.as_ref()).size(17.);
            if ui.selectable_label(false, text).clicked() {
                return Some(path.clone());
            }
        }
        None
    }
}
