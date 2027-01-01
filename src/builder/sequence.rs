//! Scene order is independent of the scene selected for editing.
use super::*;

impl Builder {
    pub fn campaign(first: Level, following: Vec<Level>, code: String, player: bool) -> Self {
        let mut b = Self::new(first, player);
        b.others = following;
        b.rules.load(code, player);
        b
    }
    pub fn document(&self) -> project::Project {
        let mut list = self.others.clone();
        list.insert(self.index, self.level.clone());
        project::Project::Canvas {
            level: list.remove(0),
            following: list,
            rules: self.rules.saved.clone(),
        }
    }
    fn select_scene(&mut self, index: usize) {
        if self.index != index {
            self.others
                .insert(self.index, std::mem::take(&mut self.level));
            self.level = self.others.remove(index);
            self.index = index;
        }
        self.clear_selection();
    }
    fn clear_selection(&mut self) {
        self.remove_pending = false;
        self.selected = None;
        self.camera = 8.;
        self.undo.clear();
        self.redo.clear();
        self.drag = None;
        self.notice.clear();
        self.run = None;
        self.delay = 0.;
        self.paused = false;
        self.remove_pending = false;
    }
    fn append(&mut self, level: Level) {
        if self.others.len() >= 15 {
            return;
        }
        self.others.push(level);
        self.select_scene(self.others.len());
    }
    fn reorder(&mut self, target: usize) {
        if self.index != target && target <= self.others.len() {
            self.index = target;
            self.remove_pending = false;
        }
    }
    pub(super) fn play(&mut self) {
        self.delay = 0.;
        self.paused = false;
        self.remove_pending = false;
        match Run::new(&self.level) {
            Ok(run) => {
                self.rules.restart();
                self.run = Some(run);
                self.notice.clear();
            }
            Err(e) => {
                self.run = None;
                self.notice = e;
            }
        }
    }
    pub(super) fn advance_scene(&mut self, dt: f32) {
        if self.paused
            || self.index == self.others.len()
            || !self.run.as_ref().is_some_and(|r| r.status == Outcome::Won)
        {
            return;
        }
        self.delay += dt.clamp(0., 0.1);
        if self.delay >= 0.75 {
            self.select_scene(self.index + 1);
            self.play();
        }
    }
    pub(super) fn scene_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(MINT, "SCENES");
            let mut index = self.index;
            egui::ComboBox::from_id_salt("scene switch")
                .width(184.)
                .selected_text(format!("{}  /  {}", self.index + 1, self.level.title))
                .show_ui(ui, |ui| {
                    for i in 0..=self.others.len() {
                        let scene = if i == self.index {
                            &self.level
                        } else {
                            &self.others[i - usize::from(i > self.index)]
                        };
                        ui.selectable_value(&mut index, i, format!("{}   {}", i + 1, scene.title));
                    }
                });
            if index != self.index {
                self.select_scene(index);
            }
            ui.add_enabled_ui(self.others.len() < 15, |ui| {
                if ui.button("+ Scene").clicked() {
                    self.append(Level {
                        title: format!("Scene {}", self.others.len() + 2),
                        ..Default::default()
                    });
                }
                if ui.button("Duplicate").clicked() {
                    let mut copy = self.level.clone();
                    copy.title =
                        format!("{} copy", copy.title.chars().take(55).collect::<String>());
                    self.append(copy);
                }
            });
            if ui
                .add_enabled(self.index > 0, egui::Button::new("Earlier"))
                .clicked()
            {
                self.reorder(self.index - 1);
            }
            if ui
                .add_enabled(self.index < self.others.len(), egui::Button::new("Later"))
                .clicked()
            {
                self.reorder(self.index + 1);
            }
            if !self.others.is_empty() {
                if self.remove_pending {
                    if ui.button("Confirm removal").clicked() {
                        self.index = self.index.min(self.others.len() - 1);
                        self.level = self.others.remove(self.index);
                        self.clear_selection();
                    }
                    if ui.button("Cancel").clicked() {
                        self.remove_pending = false;
                    }
                } else if ui.button("Remove").clicked() {
                    self.remove_pending = true;
                }
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_keeps_order_when_switching() {
        let mut b = Builder::new(Level::copper(), false);
        b.append(Level {
            title: "End".into(),
            ..Default::default()
        });
        let saved = b.document();
        b.select_scene(0);
        assert_eq!(b.document(), saved);
        b.reorder(1);
        b.select_scene(0);
        assert_eq!(b.level.title, "End");
    }
    #[test]
    fn scene_switch_clears_redo() {
        let mut b = Builder::campaign(Level::copper(), vec![Level::copper()], String::new(), false);
        let mut edited = b.level.clone();
        edited.title = "Edited".into();
        assert!(b.commit(edited));
        b.undo();
        assert!(!b.redo.is_empty());
        b.select_scene(1);
        assert!(b.undo.is_empty() && b.redo.is_empty());
        let level = b.level.clone();
        b.redo();
        assert_eq!(b.level, level);
    }
    #[test]
    fn win_advances_stop_and_final_scene() {
        let mut b = Builder::campaign(Level::copper(), vec![Level::copper()], String::new(), true);
        b.run.as_mut().unwrap().status = Outcome::Won;
        b.paused = true;
        b.advance_scene(0.1);
        assert_eq!(b.delay, 0.);
        b.paused = false;
        for _ in 0..9 {
            b.advance_scene(0.1);
        }
        assert_eq!(b.index, 1);
        assert_eq!(b.run.as_ref().unwrap().status, Outcome::Running);
        b.run.as_mut().unwrap().status = Outcome::Won;
        for _ in 0..12 {
            b.advance_scene(0.1);
        }
        assert_eq!(b.run.as_ref().unwrap().status, Outcome::Won);
    }
}

#[test]
fn script_changes_motion_and_awards_points() {
    let mut level = Level::default();
    level.nodes = vec![
        Node::new(Player, Vec2::new(1., 4.)),
        Node::new(Pickup, Vec2::new(2., 4.)),
        Node::new(Exit, Vec2::new(3., 4.)),
    ];
    let mut r = Run::new(&level).unwrap();
    let mut rules = rules::Rules::default();
    rules.load("return function(event) if event == 'collect' then return {points=80} elseif event == 'win' then return {points=20} end return {speed=8} end".into(),true);
    r.update(&level, Vec2::X, false, DT, &mut rules);
    assert!((r.pos.x - (1. + 8. * DT)).abs() < 0.0001);
    for _ in 0..50 {
        r.update(&level, Vec2::X, false, DT, &mut rules);
    }
    assert_eq!(r.status, Outcome::Won);
    assert_eq!(rules.score, 100);
}
#[test]
fn export_includes_later_assets_and_validates_exits() {
    let mut first = Level::copper();
    let mut last = first.clone();
    last.nodes[0].sprite = "second.png".into();
    let path = std::env::temp_dir().join(format!("vay-sequence-{}", std::process::id()));
    std::fs::create_dir(&path).unwrap();
    let exe = path.join("dummy");
    std::fs::write(&exe, b"test").unwrap();
    let project =
        Builder::campaign(first.clone(), vec![last.clone()], String::new(), false).document();
    assert!(project.export(&path, "two", &path, &exe).is_err());
    std::fs::write(path.join("second.png"), art::LOGO).unwrap();
    let bundle = project.export(&path, "two", &path, &exe).unwrap();
    assert_eq!(
        std::fs::read(bundle.join("sprites/second.png")).unwrap(),
        art::LOGO
    );
    assert_eq!(
        project::Project::read(&bundle.join("game.json")).unwrap(),
        project
    );
    first.nodes.retain(|n| n.kind != Exit);
    assert!(Builder::campaign(first, vec![last], String::new(), false)
        .document()
        .playable()
        .is_err());
    std::fs::remove_dir_all(path).unwrap();
}
#[test]
fn old_canvas_defaults_to_one_scene() {
    let mut old = serde_json::to_value(project::Project::copper()).unwrap();
    old.as_object_mut().unwrap().remove("following");
    old.as_object_mut().unwrap().remove("rules");
    assert_eq!(
        serde_json::from_value::<project::Project>(old).unwrap(),
        project::Project::copper()
    );
}
