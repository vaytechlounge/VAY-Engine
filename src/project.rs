use super::*;
use serde::{Deserialize, Serialize};
use signal::{Actor, Signal};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "game")]
pub enum Project {
    Canvas {
        level: builder::Level,
        #[serde(default)]
        following: Vec<builder::Level>,
        #[serde(default)]
        rules: String,
    },
    DropLab {
        scene: Scene,
        style: browser::Style,
    },
    SignalRun {
        objects: Vec<Actor>,
        #[serde(default)]
        rules: String,
        #[serde(default)]
        map: tiles::Map,
    },
}
impl Project {
    pub fn blank() -> Self {
        Self::Canvas {
            level: Default::default(),
            following: vec![],
            rules: String::new(),
        }
    }
    pub fn copper() -> Self {
        Self::Canvas {
            level: builder::Level::copper(),
            following: vec![],
            rules: String::new(),
        }
    }
    pub fn sample() -> Self {
        Self::SignalRun {
            objects: signal::template(),
            rules: String::new(),
            map: tiles::Map::sample(),
        }
    }
    pub fn board() -> Self {
        Self::DropLab {
            scene: Scene::parse(BOARD).unwrap(),
            style: browser::Style::load(BOARD).unwrap(),
        }
    }
    fn validate(&self) -> Result<(), String> {
        match self {
            Self::Canvas {
                level,
                following,
                rules,
            } => {
                if following.len() > 15 || rules.len() > 16384 {
                    return Err("Project exceeds scene or script limit".into());
                }
                for l in std::iter::once(level).chain(following) {
                    l.validate()?;
                }
                Ok(())
            }
            Self::SignalRun {
                objects,
                map,
                rules,
            } => {
                if rules.len() > 16384 {
                    return Err("Rules exceed 16 KiB".into());
                }
                signal::validate(objects).and_then(|_| map.validate(objects))
            }
            Self::DropLab { scene, style } => {
                Scene::parse(&serde_json::to_string(scene).map_err(err)?)?;
                launch::validate(&style.curve)?;
                style.effects.validate()?;
                style.animator.validate()?;
                if !(1..=30).contains(&style.fps) {
                    return Err("Invalid animation speed".into());
                }
                for name in [&style.peg, &style.ball] {
                    if !builtin(name)
                        && (!name.to_ascii_lowercase().ends_with(".png")
                            || name.contains(['/', '\\', ':'])
                            || name.chars().any(char::is_control))
                    {
                        return Err("Invalid sprite filename".into());
                    }
                }
                Ok(())
            }
        }
    }
    pub fn playable(&self) -> Result<(), String> {
        if let Self::Canvas {
            level, following, ..
        } = self
        {
            for (i, l) in std::iter::once(level).chain(following).enumerate() {
                l.playable().map_err(|e| format!("Scene {}: {e}", i + 1))?;
                if i < following.len() && !l.has_exit() {
                    return Err(format!("Scene {} needs an exit", i + 1));
                }
            }
        }
        Ok(())
    }
    pub fn read(path: &Path) -> Result<Self, String> {
        if fs::metadata(path).map_err(err)?.len() > 8 * 1024 * 1024 {
            return Err("Project exceeds 8 MiB".into());
        }
        let p: Self = serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err)?;
        p.validate()?;
        Ok(p)
    }
    pub(crate) fn write(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        let bytes = serde_json::to_vec_pretty(self).map_err(err)?;
        if bytes.len() > 8 * 1024 * 1024 {
            return Err("Project exceeds 8 MiB".into());
        }
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    "Name in use. Choose a new snapshot name.".into()
                } else {
                    err(e)
                }
            })?;
        if let Err(e) = f.write_all(&bytes).and_then(|_| f.sync_all()) {
            drop(f);
            let _ = fs::remove_file(path);
            return Err(err(e));
        }
        Ok(())
    }
    fn save(&self, root: &Path, name: &str) -> Result<(), String> {
        valid_name(name)?;
        fs::create_dir_all(root).map_err(err)?;
        self.write(&root.join(format!("{name}.json")))
    }
    pub fn export(
        &self,
        root: &Path,
        name: &str,
        sprites: &Path,
        exe: &Path,
    ) -> Result<PathBuf, String> {
        self.validate()?;
        valid_name(name)?;
        self.playable()?;
        fs::create_dir_all(root).map_err(err)?;
        let out = root.join(name);
        fs::create_dir(&out).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "Export already exists. Choose another name.".into()
            } else {
                err(e)
            }
        })?;
        let build = || -> Result<(), String> {
            self.write(&out.join("game.json"))?;
            {
                let names: Vec<&String> = match self {
                    Self::Canvas {
                        level, following, ..
                    } => std::iter::once(level)
                        .chain(following)
                        .flat_map(|s| s.textures())
                        .collect(),
                    Self::DropLab { style, .. } => vec![&style.ball, &style.peg],
                    Self::SignalRun { map, .. } => {
                        map.textures.iter().filter(|n| !n.is_empty()).collect()
                    }
                };
                for key in names.into_iter().collect::<std::collections::BTreeSet<_>>() {
                    if builtin(key) {
                        continue;
                    }
                    let path = sprites.join(key);
                    let meta = fs::symlink_metadata(&path).map_err(|e| format!("{key}: {e}"))?;
                    if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
                        return Err(format!("Invalid sprite {key}"));
                    }
                    let data = fs::read(path).map_err(err)?;
                    browser::png(&data, &egui::Context::default(), key)?;
                    let assets = out.join("sprites");
                    fs::create_dir_all(&assets).map_err(err)?;
                    fs::write(assets.join(key), data).map_err(err)?;
                }
            }
            fs::copy(
                exe,
                out.join(format!("vay-player{}", std::env::consts::EXE_SUFFIX)),
            )
            .map_err(err)?;
            Ok(())
        };
        if let Err(e) = build() {
            let _ = fs::remove_dir_all(&out);
            return Err(e);
        }
        Ok(out)
    }
}
fn builtin(name: &str) -> bool {
    matches!(name, "Amber" | "Jade" | "Orbit")
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub(crate) fn valid_name(s: &str) -> Result<(), String> {
    let upper = s.to_ascii_uppercase();
    if s.is_empty()
        || s.len() > 48
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        || matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.len() == 4
            && upper.as_bytes()[3].is_ascii_digit())
    {
        return Err(
            "Use 1–48 letters, numbers, hyphens or underscores. Avoid device names.".into(),
        );
    }
    Ok(())
}
#[derive(Default)]
pub struct Workspace {
    pub player: bool,
    pub signal: Option<Signal>,
    pub builder: Option<builder::Builder>,
    pub open: bool,
    name: String,
    pub message: String,
    pending: Option<Project>,
    pub entries: Vec<PathBuf>,
    pub start: bool,
    pub filter: String,
    pub search: ProjectSearch,
}
#[derive(Default)]
pub struct ProjectSearch {
    query: String,
    names: Vec<String>,
    pub matches: Vec<usize>,
    pub page: usize,
    deadline: Option<f64>,
}

impl ProjectSearch {
    pub fn waiting(&mut self, now: f64, changed: bool, empty: bool) -> bool {
        if empty {
            self.deadline = None;
        } else if changed {
            self.deadline = Some(now + 0.3);
        }
        if self.deadline.is_some_and(|end| now < end) {
            return true;
        }
        self.deadline = None;
        false
    }

    pub fn sync(&mut self, entries: &[PathBuf], filter: &str) {
        let rebuild = self.names.len() != entries.len();
        if !rebuild && self.query == filter {
            return;
        }
        if rebuild {
            self.names = entries
                .iter()
                .map(|p| {
                    let stem = p.file_stem().unwrap_or_default();
                    stem.to_string_lossy().to_lowercase()
                })
                .collect();
        }
        self.query = filter.to_owned();
        let key = filter.to_lowercase();
        self.matches.clear();
        for (index, name) in self.names.iter().enumerate() {
            if name.contains(&key) {
                self.matches.push(index);
            }
        }
        self.page = 0;
    }
}

impl Workspace {
    pub fn refresh(&mut self) {
        // A rename or reorder can preserve the entry count.
        self.search = ProjectSearch::default();
        self.entries.clear();
        match fs::read_dir("projects") {
            Ok(iter) => {
                self.entries = iter
                    .flatten()
                    .filter(|e| e.file_type().is_ok_and(|f| f.is_file()))
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|s| s == "json"))
                    .collect()
            }
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => self.message = err(e),
            _ => {}
        }
        self.entries.sort_by_cached_key(|p| {
            std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok())
        });
    }
}
impl DropLab {
    pub(crate) fn snapshot(&self) -> Project {
        if let Some(b) = &self.workspace.builder {
            return b.document();
        }
        if let Some(run) = &self.workspace.signal {
            Project::SignalRun {
                objects: run.actors.clone(),
                rules: run.rules.saved.clone(),
                map: run.map.clone(),
            }
        } else {
            Project::DropLab {
                scene: self.scene.clone(),
                style: self.browser.style.clone(),
            }
        }
    }
    pub fn switch_project(&mut self, p: Project) {
        self.checkpoint();
        self.track(&p);
        self.workspace.start = false;
        self.watch = Default::default();
        self.editor.clear();
        self.history = Default::default();
        self.edit = false;
        self.browser.open = false;
        self.browser.stopped_reset();
        self.camera = Camera::fit(SIZE);
        self.status.clear();
        self.workspace.builder = None;
        self.workspace.signal = match p {
            Project::Canvas {
                level,
                following,
                rules,
            } => {
                self.workspace.builder = Some(builder::Builder::campaign(
                    level,
                    following,
                    rules,
                    self.workspace.player,
                ));
                None
            }
            Project::DropLab { scene, style } => {
                self.scene = scene;
                self.browser.style = style;
                None
            }
            Project::SignalRun {
                objects,
                map,
                rules,
            } => {
                let mut s = Signal::new(objects);
                s.map = map;
                s.rules.load(rules, self.workspace.player);
                Some(s)
            }
        };
        self.reset();
        self.workspace.open = false;
        self.workspace.pending = None;
        self.workspace.message.clear();
        self.workspace.name.clear();
    }
    pub fn projects(&mut self, ctx: &egui::Context) {
        if self.workspace.player {
            return;
        }
        egui::TopBottomPanel::top("projects").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                let art = self.art.get_or_insert_with(|| art::Art::new(ctx));
                ui.image((art.logo.0.id(), Size::splat(35.)))
                    .on_hover_ui(|ui| {
                        ui.image((art.engraving.id(), Size::new(112. * brand::ASPECT, 112.)));
                        ui.monospace(format!("[ VAY ENGINE  /  v{} ]", brand::VERSION));
                    });
                ui.strong("VAY Engine");
                ui.weak(env!("CARGO_PKG_VERSION"));
                ui.separator();
                if ui.button("Projects & export").clicked() {
                    self.workspace.refresh();
                    self.recovery.scan();
                    self.workspace.open = true;
                    self.browser.open = false;
                }
                if ui
                    .selectable_label(
                        self.workspace.signal.is_none() && self.workspace.builder.is_none(),
                        "Drop Lab",
                    )
                    .clicked()
                    && (self.workspace.signal.is_some() || self.workspace.builder.is_some())
                {
                    self.workspace.pending = Some(Project::board());
                    self.workspace.open = true;
                }
                if ui
                    .selectable_label(self.workspace.signal.is_some(), "Signal Run")
                    .clicked()
                    && self.workspace.signal.is_none()
                {
                    self.workspace.pending = Some(Project::sample());
                    self.workspace.open = true;
                }
                if !self.recovery.status.is_empty() {
                    ui.small(&self.recovery.status);
                }
            });
        });
        if !self.workspace.open {
            return;
        }
        let mut open = true;
        egui::Window::new("Projects & export")
            .collapsible(false)
            .open(&mut open)
            .default_width(410.)
            .vscroll(true)
            .show(ctx, |ui| {
                if self.workspace.pending.is_some() {
                    ui.label("Replace the current workspace? Unsaved edits will be lost.");
                    ui.horizontal(|ui| {
                        if ui.button("Replace").clicked() {
                            let p = self.workspace.pending.take().unwrap();
                            self.switch_project(p);
                        }
                        if ui.button("Cancel").clicked() {
                            self.workspace.pending = None;
                            self.workspace.refresh();
                        }
                    });
                    return;
                }
                ui.heading("New project");
                ui.horizontal(|ui| {
                    if ui.button("Blank 2D").clicked() {
                        self.workspace.pending = Some(Project::blank());
                    }
                    if ui.button("Copper Crossing").clicked() {
                        self.workspace.pending = Some(Project::copper());
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Drop Lab").clicked() {
                        self.workspace.pending = Some(Project::board());
                    }
                    if ui.button("Signal Run").clicked() {
                        self.workspace.pending = Some(Project::sample());
                    }
                });
                ui.separator();
                ui.heading("Current project");
                ui.add(
                    egui::TextEdit::singleline(&mut self.workspace.name).hint_text("Snapshot name"),
                );
                ui.small("Each snapshot and export needs an unused name.");
                let ready = !self.editor.pending(&self.scene);
                if !ready {
                    ui.colored_label(GOLD, "Apply or revert peg edits first.");
                }
                ui.add_enabled_ui(ready, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Save snapshot").clicked() {
                            let name = &self.workspace.name;
                            self.workspace.message =
                                match self.snapshot().save(Path::new("projects"), name) {
                                    Ok(()) => format!("Saved projects/{name}.json"),
                                    Err(e) => e,
                                };
                            self.workspace.refresh();
                        }
                        if ui.button("Export player").clicked() {
                            self.workspace.message =
                                match std::env::current_exe().map_err(err).and_then(|exe| {
                                    self.snapshot().export(
                                        Path::new("dist"),
                                        &self.workspace.name,
                                        Path::new("sprites"),
                                        &exe,
                                    )
                                }) {
                                    Ok(path) => format!(
                                        "Ready in {}. Keep the entire folder together.",
                                        path.display()
                                    ),
                                    Err(e) => e,
                                };
                        }
                    });
                });
                if !self.workspace.message.is_empty() {
                    ui.colored_label(GOLD, &self.workspace.message);
                }
                ui.separator();
                if let Some(file) = self.recovery.menu(ui) {
                    match Project::read(&file) {
                        Ok(p) => self.workspace.pending = Some(p),
                        Err(e) => self.workspace.message = e,
                    }
                }
                ui.heading("Saved snapshots");
                if self.workspace.entries.is_empty() {
                    ui.weak("No projects saved yet. Save this project to add it here.");
                }
                egui::ScrollArea::vertical()
                    .max_height(165.)
                    .show(ui, |ui| {
                        for path in &self.workspace.entries {
                            if ui
                                .button(path.file_stem().unwrap().to_string_lossy().as_ref())
                                .clicked()
                            {
                                match Project::read(path) {
                                    Ok(p) => {
                                        self.workspace.pending = Some(p);
                                    }
                                    Err(e) => self.workspace.message = e,
                                }
                            }
                        }
                    });
            });
        if !open {
            self.workspace.open = false;
            self.workspace.pending = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scratch(key: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vay-{}-{}-{}",
            std::process::id(),
            key,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }
    #[test]
    fn snapshots_never_overwrite() {
        let dir = scratch("save");
        for name in ["", "../outside", "A/B", "LPT1", "C:dir", "aux"] {
            assert!(Project::sample().save(&dir, name).is_err())
        }
        let p = Project::sample();
        p.save(&dir, "level-1").unwrap();
        assert!(Project::board().save(&dir, "level-1").is_err());
        assert_eq!(Project::read(&dir.join("level-1.json")).unwrap(), p);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn bundle_only_selected_sprites() {
        let dir = scratch("export");
        let exe = dir.join("source");
        fs::write(&exe, b"test player").unwrap();
        let mut p = Project::board();
        if let Project::DropLab { style, .. } = &mut p {
            style.ball = "my.png".into();
        }
        assert!(p.export(&dir, "level", &dir, &exe).is_err());
        assert!(!dir.join("level").exists());
        fs::write(dir.join("my.png"), art::LOGO).unwrap();
        fs::write(dir.join("unused.png"), art::LOGO).unwrap();
        let dest = p.export(&dir, "level", &dir, &exe).unwrap();
        assert_eq!(fs::read(dest.join("sprites/my.png")).unwrap(), art::LOGO);
        assert!(!dest.join("sprites/unused.png").exists());
        assert!(p.export(&dir, "level", &dir, &exe).is_err());
        assert_eq!(Project::read(&dest.join("game.json")).unwrap(), p);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn invalid_asset_path_rejected() {
        let mut p = Project::board();
        if let Project::DropLab { style, .. } = &mut p {
            style.peg = "../test.png".into();
        }
        assert!(p.validate().is_err());
    }
    #[test]
    fn template_switch_resets_transient_state() {
        let mut app = DropLab::with_audio(None);
        app.fire(5.);
        app.edit = true;
        app.switch_project(Project::sample());
        assert_eq!(app.snapshot(), Project::sample());
        app.switch_project(Project::board());
        assert!(!app.edit);
        assert_eq!(app.sim.active(), 0);
        assert_eq!(app.snapshot(), Project::board());
    }
}

#[cfg(test)]
mod compatibility {
    use super::*;
    #[test]
    fn old_snapshot_and_new_settings() {
        let mut legacy = serde_json::to_value(Project::sample()).unwrap();
        legacy.as_object_mut().unwrap().remove("map");
        let p: Project = serde_json::from_value(legacy).unwrap();
        p.validate().unwrap();
        if let Project::SignalRun { map, .. } = p {
            assert_eq!(map, tiles::Map::default())
        } else {
            panic!()
        }
        let mut app = DropLab::with_audio(None);
        app.browser.style.effects.burst.count = 31;
        app.browser.style.curve = vec![1.; 257];
        let p = app.snapshot();
        let saved = serde_json::to_vec(&p).unwrap();
        let restored = serde_json::from_slice::<Project>(&saved).unwrap();
        restored.validate().unwrap();
        assert_eq!(p, restored);
    }
}

#[test]
fn export_signal_assets_and_script() {
    let dir = std::env::temp_dir().join(format!(
        "vay-terrain-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("tile.png"), art::LOGO).unwrap();
    let mut p = Project::sample();
    if let Project::SignalRun { map, rules, .. } = &mut p {
        map.textures[1] = "tile.png".into();
        *rules = crate::rules::EXAMPLE.into();
    }
    let out = p
        .export(&dir, "custom", &dir, &std::env::current_exe().unwrap())
        .unwrap();
    assert_eq!(fs::read(out.join("sprites/tile.png")).unwrap(), art::LOGO);
    let game = Project::read(&out.join("game.json")).unwrap();
    assert_eq!(game, p);
    for player in [false, true] {
        let mut app = DropLab::with_audio(None);
        app.workspace.player = player;
        app.switch_project(game.clone());
        let mut run = app.workspace.signal.take().unwrap();
        run.rules.event("collect", 0., DT, Vec2::ZERO, 1);
        assert_eq!(run.rules.score, if player { 25 } else { 0 });
        let ctx = egui::Context::default();
        run.textures.refresh(&ctx, &out.join("sprites"));
        let frame = ctx.run(Default::default(), |ctx| run.show(ctx, player, false));
        assert!(!frame.shapes.is_empty());
    }
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn reject_unsafe_tile_filename() {
    let mut p = Project::sample();
    if let Project::SignalRun { map, .. } = &mut p {
        map.textures[2] = "../other.png".into();
    }
    assert!(p.validate().is_err());
}

#[test]
fn editable_blank_and_copper_roundtrip() {
    let mut app = DropLab::with_audio(None);
    for project in [Project::blank(), Project::copper()] {
        let json = serde_json::to_vec(&project).unwrap();
        app.switch_project(serde_json::from_slice(&json).unwrap());
        assert_eq!(app.snapshot(), project);
        assert!(app.workspace.signal.is_none());
        assert!(app.workspace.builder.is_some());
    }
    app.switch_project(Project::board());
    assert!(app.workspace.builder.is_none());
}

#[test]
fn builder_export_checks_and_copies_sprites() {
    let dir = std::env::temp_dir().join(format!(
        "vay-blank-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let exe = dir.join("binary");
    fs::write(&exe, b"test").unwrap();
    Project::blank().save(&dir, "draft").unwrap();
    assert!(Project::blank()
        .export(&dir, "draft-game", &dir, &exe)
        .is_err());
    let mut data = serde_json::to_value(Project::copper()).unwrap();
    data["level"]["nodes"][0]["sprite"] = "robot.png".into();
    let game: Project = serde_json::from_value(data).unwrap();
    assert!(game.export(&dir, "bundle", &dir, &exe).is_err());
    fs::write(dir.join("robot.png"), art::LOGO).unwrap();
    let out = game.export(&dir, "bundle", &dir, &exe).unwrap();
    assert_eq!(fs::read(out.join("sprites/robot.png")).unwrap(), art::LOGO);
    assert_eq!(Project::read(&out.join("game.json")).unwrap(), game);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn search_waits_for_quiet_and_clears_immediately() {
    let mut s = ProjectSearch::default();
    let paths = [PathBuf::from("One.json"), PathBuf::from("Öland.json")];
    assert!(s.waiting(0., true, false));
    assert!(s.waiting(0.2, true, false));
    assert!(s.waiting(0.4, false, false));
    assert!(!s.waiting(0.51, false, false));
    s.sync(&paths, "öL");
    assert_eq!(s.matches, [1]);
    s.page = 1;
    s.sync(&paths, "öL");
    assert_eq!(s.page, 1);
    assert!(s.waiting(1., true, false));
    assert!(!s.waiting(1.1, true, true));
    s.sync(&paths, "");
    assert_eq!(s.matches, [0, 1]);
    assert_eq!(s.page, 0);
}
