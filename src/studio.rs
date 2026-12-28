use super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs,
    io::{Read, Write},
    path::Path,
};

const SETTINGS: &str = "vay-editor.local.json";
const TABS: [&str; 5] = ["Assets", "Prefabs", "Animator", "Performance", "Keys"];
const KEYS: [egui::Key; 8] = [
    egui::Key::F1,
    egui::Key::F2,
    egui::Key::F3,
    egui::Key::F4,
    egui::Key::F5,
    egui::Key::F6,
    egui::Key::F7,
    egui::Key::F8,
];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Bindings([usize; 5]);
impl Default for Bindings {
    fn default() -> Self {
        Self([1, 2, 3, 4, 5])
    }
}
impl Bindings {
    fn valid(&self) -> bool {
        self.0
            .iter()
            .enumerate()
            .all(|(i, k)| (1..=8).contains(k) && !self.0[..i].contains(k))
    }
    fn assign(&mut self, i: usize, k: usize) {
        if let Some(j) = self.0.iter().position(|&v| v == k) {
            self.0.swap(i, j)
        } else {
            self.0[i] = k;
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "data")]
pub enum Prefab {
    Node(builder::Node),
    Peg(Peg),
    Actor(signal::Actor),
}
impl Prefab {
    fn label(&self) -> String {
        match self {
            Self::Node(_) => "2D".into(),
            Self::Peg(_) => "Peg".into(),
            Self::Actor(a) => format!("{:?}", a.behavior),
        }
    }
    fn save(&self, dir: &Path, name: &str) -> Result<(), String> {
        project::valid_name(name)?;
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_new(dir, &format!("{name}.json"), &data)
    }
}
fn write_new(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(name);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| format!("{name} · {e}"))?;
    if let Err(e) = file.write_all(bytes) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e.to_string());
    }
    Ok(())
}
fn free_slots(dir: &Path) -> Result<usize, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(32),
        Err(e) => return Err(e.to_string()),
    };
    let count = entries
        .flatten()
        .filter(|e| {
            e.path()
                .extension()
                .is_some_and(|v| v.eq_ignore_ascii_case("png"))
        })
        .take(32)
        .count();
    Ok(32 - count)
}

fn import(
    ctx: &egui::Context,
    dir: &Path,
    path: &Path,
    remaining: &mut usize,
) -> Result<String, String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Invalid filename")?;
    if !name.to_ascii_lowercase().ends_with(".png")
        || name.contains(['/', '\\', ':'])
        || name.chars().any(char::is_control)
    {
        return Err("Drop a local PNG file".into());
    }
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
        return Err(format!("{name} · Expected a file up to 4 MiB"));
    }
    if *remaining == 0 {
        return Err("Sprite folder already contains 32 PNGs".into());
    }
    let mut data = vec![];
    fs::File::open(path)
        .and_then(|f| f.take(4194305).read_to_end(&mut data))
        .map_err(|e| e.to_string())?;
    if data.len() > 4194304 {
        return Err("File exceeds 4 MiB".into());
    }
    browser::png(&data, ctx, name)?;
    write_new(dir, name, &data)?;
    *remaining -= 1;
    Ok(format!("Imported {name}"))
}
#[derive(Default)]
pub struct Studio {
    tab: Option<usize>,
    message: String,
    name: String,
    items: Vec<(String, Prefab)>,
    keys: Bindings,
    frames: VecDeque<f32>,
    cpu: Option<f32>,
}
impl Studio {
    pub fn init(&mut self) {
        self.keys = fs::read(SETTINGS)
            .ok()
            .and_then(|data| serde_json::from_slice::<Bindings>(&data).ok())
            .filter(Bindings::valid)
            .unwrap_or_default();
        self.refresh();
    }
    fn refresh(&mut self) {
        self.items.clear();
        if let Ok(entries) = fs::read_dir("prefabs") {
            for entry in entries.flatten() {
                let path = entry.path();
                if !entry.file_type().is_ok_and(|t| t.is_file())
                    || !entry.metadata().is_ok_and(|m| m.len() < 16384)
                    || !path.extension().is_some_and(|s| s == "json")
                {
                    continue;
                }
                if let Some(p) = fs::read(&path)
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                {
                    self.items
                        .push((path.file_stem().unwrap().to_string_lossy().into_owned(), p));
                }
            }
        }
        self.items.sort_by(|a, b| a.0.cmp(&b.0));
    }
    fn toggle(&mut self, i: usize) {
        self.tab = if self.tab == Some(i) { None } else { Some(i) };
        self.message.clear();
    }
    fn preferences(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, label) in TABS.iter().enumerate() {
                ui.label(*label);
                let mut k = self.keys.0[i];
                egui::ComboBox::from_id_salt(i)
                    .width(48.)
                    .selected_text(format!("F{k}"))
                    .show_ui(ui, |ui| {
                        for n in 1..=8 {
                            ui.selectable_value(&mut k, n, format!("F{n}"));
                        }
                    });
                self.keys.assign(i, k);
            }
            if ui.button("Defaults").clicked() {
                self.keys = Default::default();
            }
            if ui.button("Save keys").clicked() {
                self.message = match fs::write(SETTINGS, serde_json::to_vec(&self.keys).unwrap()) {
                    Ok(()) => "Saved local bindings".into(),
                    Err(e) => e.to_string(),
                };
            }
        });
        ui.small("Choosing an assigned key swaps the two bindings. Game controls stay unchanged.");
    }
    fn performance(&self, ui: &mut egui::Ui, objects: usize, sparks: usize) {
        let mean = self.frames.iter().sum::<f32>() / self.frames.len().max(1) as f32;
        let cpu = self
            .cpu
            .map(|s| format!("{:.2} ms CPU", s * 1000.))
            .unwrap_or("CPU unavailable".into());
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(MINT, format!("{:.1} FPS", 1. / mean.max(0.0001)));
            ui.monospace(format!(
                "{:.1} ms / frame    {cpu}    {objects} objects    {sparks} particles",
                1000. * mean
            ));
        });
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.), egui::Sense::hover());
        let paint = ui.painter_at(rect);
        paint.rect_filled(rect, 3., INK);
        for (i, s) in self.frames.iter().enumerate() {
            let x = rect.left() + rect.width() * i as f32 / 120.;
            let height = (s * 1000.).min(41.);
            paint.line_segment(
                [
                    egui::pos2(x, rect.bottom()),
                    egui::pos2(x, rect.bottom() - height),
                ],
                (rect.width() / 125., if *s > 0.02 { GOLD } else { MINT }),
            );
        }
        ui.ctx().request_repaint();
    }
}
impl DropLab {
    fn current_prefab(&self) -> Option<Prefab> {
        if let Some(b) = &self.workspace.builder {
            return b.prefab().map(Prefab::Node);
        }
        if let Some(run) = &self.workspace.signal {
            return run.prefab().map(Prefab::Actor);
        }
        self.editor.prefab().map(Prefab::Peg)
    }
    fn instantiate(&mut self, p: Prefab) -> Result<(), String> {
        if let Some(b) = &mut self.workspace.builder {
            return if let Prefab::Node(node) = p {
                b.place(node)
            } else {
                Err("Choose a 2D prefab".into())
            };
        }
        match (p, &mut self.workspace.signal) {
            (Prefab::Actor(a), Some(run)) => run.spawn_prefab(a),
            (Prefab::Peg(mut p), None) => {
                if self.editor.pending(&self.scene) {
                    return Err("Apply or revert the current edit first".into());
                }
                for n in 0..=420 {
                    if n > 0 {
                        p.position = [
                            0.5 + ((n - 1) % 30) as f32 * 0.5,
                            1.25 + ((n - 1) / 30) as f32 * 0.5,
                        ];
                    }
                    if self.scene.validate_peg(None, &p).is_ok() {
                        self.edit = true;
                        self.commit_peg(None, p);
                        return Ok(());
                    }
                }
                Err("Invalid peg or no free position".into())
            }
            _ => Err("Choose a prefab for the current template".into()),
        }
    }
    fn prefabs(&mut self, ui: &mut egui::Ui) {
        let item = self.current_prefab();
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.studio.name)
                    .hint_text("Prefab name")
                    .desired_width(170.),
            );
            if ui
                .add_enabled(item.is_some(), egui::Button::new("Save selection"))
                .clicked()
            {
                let result = item.unwrap().save(Path::new("prefabs"), &self.studio.name);
                self.studio.message = result.err().unwrap_or("Saved locally".into());
                self.studio.refresh();
            }
            if ui.button("Refresh").clicked() {
                self.studio.refresh();
            }
            ui.small("Select an object in edit mode.");
        });
        let mut insert = None;
        ui.horizontal_wrapped(|ui| {
            let mut any = false;
            for (name, p) in &self.studio.items {
                if matches!(p, Prefab::Node(_)) != self.workspace.builder.is_some()
                    || matches!(p, Prefab::Actor(_)) != self.workspace.signal.is_some()
                {
                    continue;
                }
                any = true;
                if ui.button(format!("+  {name}  ·  {}", p.label())).clicked() {
                    insert = Some(p.clone());
                }
            }
            if !any {
                ui.weak("No prefabs yet. Select an object and use Save selection.");
            }
        });
        if let Some(p) = insert {
            self.studio.message = self
                .instantiate(p)
                .err()
                .unwrap_or("Added an independent copy".into());
        }
    }
    pub fn dock(&mut self, ctx: &egui::Context, cpu: Option<f32>) {
        if self.workspace.player {
            return;
        }
        let dt = ctx.input(|i| i.unstable_dt);
        if dt.is_finite() && dt > 0. {
            if self.studio.frames.len() >= 120 {
                self.studio.frames.pop_front();
            }
            self.studio.frames.push_back(dt);
        }
        self.studio.cpu = cpu;
        if !ctx.wants_keyboard_input() && !self.workspace.open {
            for i in 0..TABS.len() {
                if ctx.input(|s| {
                    s.modifiers.is_none() && s.key_pressed(KEYS[self.studio.keys.0[i] - 1])
                }) {
                    self.studio.toggle(i);
                }
            }
        }
        let files = ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        if !files.is_empty() {
            let mut results = vec![];
            let dir = Path::new("sprites");
            let mut slots = free_slots(dir);
            for f in files {
                results.push(match f.path {
                    Some(path) => match &mut slots {
                        Ok(left) => import(ctx, dir, &path, left).unwrap_or_else(|e| e),
                        Err(e) => e.clone(),
                    },
                    None => "Drop local files only".into(),
                });
            }
            self.studio.message = results.join("   /   ");
            self.studio.tab = Some(0);
            self.browser.refresh(ctx, Path::new("sprites"));
            if let Some(b) = &mut self.workspace.builder {
                b.textures.share_assets_from(&self.browser);
            }
            if let Some(run) = &mut self.workspace.signal {
                run.textures.share_assets_from(&self.browser);
            }
        }
        let expanded = self.studio.tab.is_some();
        egui::TopBottomPanel::bottom(if expanded { "shelf" } else { "tabs" })
            .resizable(expanded)
            .default_height(if expanded { 150. } else { 30. })
            .height_range(if expanded {
                100.0..=(ctx.screen_rect().height() * 0.42).max(100.)
            } else {
                30.0..=30.
            })
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, label) in TABS.iter().enumerate() {
                        if ui
                            .selectable_label(
                                self.studio.tab == Some(i),
                                format!("{}  F{}", label, self.studio.keys.0[i]),
                            )
                            .clicked()
                        {
                            self.studio.toggle(i);
                        }
                    }
                });
                if let Some(tab) = self.studio.tab {
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("shelf-body")
                        .show(ui, |ui| {
                            match tab {
                                0 => {
                                    if let Some(b) = &mut self.workspace.builder {
                                        b.shelf(ui);
                                    } else if let Some(run) = &mut self.workspace.signal {
                                        run.textures.shelf(ui, Some(&mut run.map.textures))
                                    } else {
                                        self.browser.shelf(ui, None)
                                    }
                                }
                                1 => self.prefabs(ui),
                                2 => {
                                    if self.workspace.signal.is_none()
                                        && self.workspace.builder.is_none()
                                    {
                                        self.browser.animator_panel(ui)
                                    } else {
                                        ui.label("Animation states control Drop Lab sprites.");
                                    }
                                }
                                3 => {
                                    let (count, sparks) = self
                                        .workspace
                                        .signal
                                        .as_ref()
                                        .map(|s| (s.actors.len(), 0))
                                        .unwrap_or((
                                            self.scene.pegs.len() + self.sim.active(),
                                            self.sim.sparks.len(),
                                        ));
                                    let (count, sparks) = self
                                        .workspace
                                        .builder
                                        .as_ref()
                                        .map_or((count, sparks), |b| (b.level.nodes.len(), 0));
                                    self.studio.performance(ui, count, sparks);
                                }
                                _ => self.studio.preferences(ui),
                            }
                            if !self.studio.message.is_empty() {
                                ui.colored_label(GOLD, &self.studio.message);
                            }
                        });
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(tag: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "vay-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        path
    }
    #[test]
    fn import_rejects_collisions_and_bad_images() {
        let dir = temp("png");
        let dest = dir.join("sprites");
        let path = dir.join("tile.png");
        let ctx = egui::Context::default();
        let mut slots = free_slots(&dest).unwrap();
        assert_eq!(slots, 32);
        fs::write(&path, b"broken").unwrap();
        assert!(import(&ctx, &dest, &path, &mut slots).is_err());
        assert!(!dest.exists());
        fs::write(&path, art::LOGO).unwrap();
        import(&ctx, &dest, &path, &mut slots).unwrap();
        assert!(import(&ctx, &dest, &path, &mut slots).is_err());
        assert_eq!(slots, 31);
        assert_eq!(slots, free_slots(&dest).unwrap());
        for i in 0..31 {
            fs::write(dest.join(format!("{i}.PNG")), b"").unwrap();
        }
        assert_eq!(free_slots(&dest).unwrap(), 0);
        assert_eq!(fs::read(dest.join("tile.png")).unwrap(), art::LOGO);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn saved_prefab_roundtrip() {
        let dir = temp("prefab");
        let mut app = DropLab::with_audio(None);
        let p = Prefab::Peg(app.scene.pegs[0].clone());
        assert!(p.save(&dir, "../escape").is_err());
        p.save(&dir, "pin").unwrap();
        assert!(p.save(&dir, "pin").is_err());
        let restored = serde_json::from_slice(&fs::read(dir.join("pin.json")).unwrap()).unwrap();
        assert_eq!(p, restored);
        let n = app.scene.pegs.len();
        app.instantiate(restored).unwrap();
        assert_eq!(app.scene.pegs.len(), n + 1);
        assert_ne!(app.scene.pegs[0].position, app.scene.pegs[n].position);
        assert!(app.history.can_undo());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn actor_reuse_keeps_single_pilot() {
        let mut run = signal::Signal::new(signal::template());
        assert!(run.spawn_prefab(run.actors[0].clone()).is_err());
        let a = run.actors[1].clone();
        run.spawn_prefab(a.clone()).unwrap();
        let b = run.prefab().unwrap();
        assert_eq!(a.behavior, b.behavior);
        assert_ne!(a.position, b.position);
    }
    #[test]
    fn swapping_bindings_keeps_unique_keys() {
        let mut keys = Bindings::default();
        keys.assign(0, 3);
        assert_eq!(keys.0, [3, 2, 1, 4, 5]);
        assert!(keys.valid());
        keys.assign(3, 8);
        assert!(keys.valid());
        assert!(!Bindings([1, 1, 2, 3, 4]).valid());
        assert!(!Bindings([0, 2, 3, 4, 5]).valid());
    }
    #[test]
    fn shelf_tabs_render_and_stats_are_bounded() {
        let mut app = DropLab::with_audio(None);
        let ctx = egui::Context::default();
        for (w, h) in [
            (700., 420.),
            (800., 600.),
            (1280., 720.),
            (1920., 1080.),
            (2560., 1440.),
        ] {
            let size = egui::vec2(w, h);
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for i in 0..25 {
                app.studio.tab = Some(i % 5);
                let input = egui::RawInput {
                    screen_rect: Some(rect),
                    ..Default::default()
                };
                let out = ctx.run(input, |ctx| {
                    app.dock(ctx, Some(0.001));
                    assert!(ctx.available_rect().height() > 0.);
                });
                assert!(!out.shapes.is_empty());
            }
        }
        assert_eq!(app.studio.frames.len(), 120);
        app.workspace.player = true;
        let _ = ctx.run(Default::default(), |ctx| app.dock(ctx, None));
        assert_eq!(app.studio.cpu, Some(0.001));
    }
}
