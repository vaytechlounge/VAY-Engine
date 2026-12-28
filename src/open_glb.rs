//! An independent, session-only preview. Never write to a dropped file.
use super::{egui, instances, Preview, Sample, Scene, Vec3};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::mpsc,
};

const MAX_BYTES: u64 = 8 * 1024 * 1024;
pub(super) struct ModelFile {
    name: String,
    pub(super) original: Scene,
}

impl ModelFile {
    pub(super) fn read(path: &Path) -> Result<Self, String> {
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("glb"))
        {
            return Err("Choose a .glb file".into());
        }
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() > MAX_BYTES {
            return Err("Choose a regular GLB file up to 8 MiB".into());
        }
        let mut bytes = Vec::new();
        fs::File::open(path)
            .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("File exceeds 8 MiB".into());
        }
        let mut original = instances::load(Sample::File, &bytes)?;
        // Keep the opening camera for the two examples. Bring off-center
        // geometry into view without baking a change into its transforms.
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = -min;
        for p in original
            .objects
            .iter()
            .flat_map(|o| o.triangles())
            .flatten()
        {
            if !p.is_finite() || p.abs().max_element() > 10_000. {
                return Err("Geometry outside the preview range".into());
            }
            min = min.min(p);
            max = max.max(p);
        }
        let radius = (max - min).length() * 0.5;
        if radius <= 0. || radius > 25. {
            return Err("Use nonempty geometry with a bounding radius up to 25 units".into());
        }
        if bytes != include_bytes!("../docs/nested.glb").as_slice()
            && bytes != include_bytes!("../docs/instances.glb").as_slice()
        {
            original.camera.target = (min + max) * 0.5;
            original.camera.distance = (3. * radius).max(1.);
        }
        Ok(Self {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            original,
        })
    }
}

#[derive(Default)]
pub(super) struct Files {
    pub(super) current: Option<ModelFile>,
    pending: Option<ModelFile>,
    loading: Option<mpsc::Receiver<Result<ModelFile, String>>>,
    path: String,
    show_path: bool,
}

impl Preview {
    fn install(&mut self, file: ModelFile) {
        let next = file.original.clone();
        if self.scene.sample == Sample::File {
            self.scene = next;
        } else {
            self.inactive.retain(|s| s.sample != Sample::File);
            self.inactive.push(std::mem::replace(&mut self.scene, next));
        }
        self.files.current = Some(file);
        self.status.clear();
        self.files.show_path = false;
    }

    fn finish_open(&mut self, result: Result<ModelFile, String>) {
        match result {
            Err(e) => self.status = format!("Open failed: {e}"),
            Ok(file) if self.files.current.is_some() => {
                self.status.clear();
                self.files.pending = Some(file);
            }
            Ok(file) => self.install(file),
        }
    }

    fn request_open(&mut self, ctx: &egui::Context, path: PathBuf) {
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        match std::thread::Builder::new().spawn(move || {
            let _ = tx.send(ModelFile::read(&path));
            ctx.request_repaint();
        }) {
            Ok(_) => {
                self.files.loading = Some(rx);
                self.status.clear();
            }
            Err(e) => self.status = format!("Open failed: {e}"),
        }
    }

    pub(super) fn file_ui(&mut self, ui: &mut egui::Ui) {
        if let Some(rx) = &self.files.loading {
            let result = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    // Keep the active model visible and reserve the normal button slot.
                    ui.add_enabled_ui(false, |ui| {
                        ui.add_sized([84., 20.], egui::Button::new("Loading…"));
                    });
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(100));
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => Err("Could not read GLB".into()),
                Ok(result) => result,
            };
            self.files.loading = None;
            self.finish_open(result);
        }
        if let Some(pending) = &self.files.pending {
            ui.label(format!(
                "Replace the open file and discard its edits for {}?",
                pending.name
            ));
            if ui.button("Replace").clicked() {
                if let Some(file) = self.files.pending.take() {
                    self.install(file);
                }
            } else if ui.button("Cancel").clicked() {
                self.files.pending = None;
            }
            return;
        }
        let open = egui::Button::new("Open GLB").selected(self.files.show_path);
        if ui
            .add_sized([84., 20.], open)
            .on_hover_text("Drop a trusted .glb file here or enter a path")
            .clicked()
        {
            self.files.show_path = !self.files.show_path;
        }
        let dropped = ui.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()));
        if let Some(path) = dropped {
            self.request_open(ui.ctx(), path);
        } else if self.files.show_path {
            let entry = ui.add(
                egui::TextEdit::singleline(&mut self.files.path)
                    .hint_text("Path to a local .glb")
                    .desired_width(195.),
            );
            if ui.button("Load").clicked()
                || (entry.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            {
                let path = self.files.path.trim().trim_matches('"').to_owned();
                self.request_open(ui.ctx(), path.into());
            }
        }
    }

    pub(super) fn file_label(&self, ui: &mut egui::Ui) {
        if let Some(file) = &self.files.current {
            ui.small(format!("{} · session only", file.name));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Shape;
    use super::*;
    use std::sync::Arc;

    #[test]
    fn loading_keeps_scene_and_reports_a_disconnected_reader() {
        let ctx = egui::Context::default();
        let mut p = Preview::default();
        let selected = p.scene.selected;
        let before = p.scene.objects[selected].transform();
        let (tx, rx) = mpsc::channel();
        p.files.loading = Some(rx);
        let draw = |p: &mut Preview| {
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| p.file_ui(ui));
            });
        };
        draw(&mut p);
        assert!(p.files.loading.is_some());
        drop(tx);
        draw(&mut p);
        assert!(p.files.loading.is_none());
        assert!(p.status.contains("Could not read GLB"));
        assert_eq!(p.scene.selected, selected);
        assert_eq!(p.scene.objects[selected].transform(), before);
    }

    #[test]
    fn disk_glb_matches_bundled_pick_frame_and_instances() {
        let mut file = ModelFile::read(Path::new("docs/nested.glb"))
            .unwrap()
            .original;
        let mut builtin = Sample::Nested.scene();
        assert_eq!(file.camera, builtin.camera);
        assert_eq!(file.objects.len(), builtin.objects.len());
        assert!(file.sample.path().is_none());
        let [a, b] = &file.objects[..] else { panic!() };
        let (Shape::Mesh(left), Shape::Mesh(right)) = (&a.shape, &b.shape) else {
            panic!()
        };
        assert!(Arc::ptr_eq(left, right));
        for (a, b) in file.objects.iter().zip(&builtin.objects) {
            assert_eq!(a.path, b.path);
            assert_eq!(a.transform(), b.transform());
            assert_eq!(a.triangles(), b.triangles());
        }
        for aspect in [0.55, 1., 1.9] {
            for scene in [&mut file, &mut builtin] {
                scene.reset_camera();
                assert_eq!(scene.pick(scene.camera.matrix(aspect), 0., 0.), Some(1));
                scene.camera.frame(&scene.objects[1], aspect);
                assert_eq!(scene.pick(scene.camera.matrix(aspect), 0., 0.), Some(1));
            }
            assert_eq!(file.camera, builtin.camera);
        }
    }

    #[test]
    fn disk_glb_failed_open_keeps_unsaved_edit_selection_camera_undo_and_redo() {
        let dir = std::env::temp_dir().join(format!("vay-import-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("cristal 雪.GLB");
        let bytes = include_bytes!("../docs/nested.glb");
        fs::write(&path, bytes).unwrap();
        let mut p = Preview::default();
        p.switch_sample(Sample::Nested);
        for sample in [Sample::Nested, Sample::File] {
            if sample == Sample::File {
                fs::write(&path, bytes).unwrap();
                p.finish_open(ModelFile::read(&path));
            }
            let before = p.scene.objects[1].transform();
            p.scene.objects[1].pos.x = 2.5;
            p.scene.history.record(before);
            let view = p.scene.camera.matrix(1.);
            p.scene.selected = p.scene.pick(view, 0., 0.).unwrap();
            assert_eq!(p.scene.selected, 0);
            let teal = p.scene.objects[0].transform();
            p.scene.camera.yaw += 0.3;
            let camera = p.scene.camera.clone();
            for n in [0, 10, 256, bytes.len() / 2, bytes.len() - 1] {
                fs::write(&path, &bytes[..n]).unwrap();
                p.finish_open(ModelFile::read(&path));
                assert!(p.status.starts_with("Open failed"));
                assert_eq!(p.scene.sample, sample);
                assert_eq!(p.scene.camera, camera);
                assert_eq!(p.scene.selected, 0);
                assert_eq!(p.scene.objects[1].pos.x, 2.5);
            }
            p.scene.undo();
            assert_eq!(p.scene.objects[1].transform(), before);
            assert_eq!(p.scene.objects[0].transform(), teal);
            assert_eq!(p.scene.selected, 0);
            p.finish_open(ModelFile::read(&path));
            p.scene.redo();
            assert_eq!(p.scene.objects[1].pos.x, 2.5);
        }
        p.finish_open(ModelFile::read(Path::new("docs/instances.glb")));
        assert!(p.files.pending.is_some());
        assert_eq!(p.scene.objects[1].pos.x, 2.5);
        p.switch_sample(Sample::Nested);
        assert_eq!(p.scene.objects[1].pos.x, 2.5);
        p.switch_sample(Sample::File);
        let replacement = p.files.pending.take().unwrap();
        p.install(replacement);
        assert_eq!(p.scene.objects[1].pos.x, 0.25);
        assert!(!p.scene.history.can_undo());
        assert_eq!(fs::read(&path).unwrap(), &bytes[..bytes.len() - 1]);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    fn changed(edit: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
        let mut glb = gltf::binary::Glb::from_slice(include_bytes!("../docs/nested.glb")).unwrap();
        let mut root = serde_json::from_slice(&glb.json).unwrap();
        edit(&mut root);
        glb.json = serde_json::to_vec(&root).unwrap().into();
        glb.to_vec().unwrap()
    }

    #[test]
    fn disk_glb_supports_multiple_meshes_and_unindexed_triangles() {
        let data = changed(|v| {
            let mut other = v["meshes"][0].clone();
            other["primitives"][0]
                .as_object_mut()
                .unwrap()
                .remove("indices");
            v["meshes"].as_array_mut().unwrap().push(other);
            v["nodes"][3]["mesh"] = 1.into();
            v.as_object_mut().unwrap().remove("scene");
        });
        let file = instances::load(Sample::File, &data).unwrap();
        assert_eq!(file.objects[0].triangles().len(), 80);
        assert_eq!(file.objects[1].triangles().len(), 14);
    }

    #[test]
    fn disk_glb_rejects_invalid_hierarchy_buffers_and_unsupported_meshes() {
        use serde_json::json;
        for (pointer, value) in [
            ("/nodes/4/children", json!([4])),
            ("/scenes/0/nodes", json!([0, 0])),
            ("/scenes/0/nodes", json!([])),
            ("/accessors/0/count", json!(0)),
            ("/accessors/0/count", json!(999999999)),
            ("/accessors/0/count", json!(3)),
            ("/accessors/0/type", json!("VEC2")),
            ("/meshes/0/primitives/0/attributes/POSITION", json!(10)),
            ("/bufferViews/1/byteOffset", json!(99999999)),
            ("/nodes/4/scale", json!([0, 1, 1])),
        ] {
            let data = changed(|v| *v.pointer_mut(pointer).unwrap() = value);
            assert!(instances::load(Sample::File, &data).is_err(), "{pointer}");
        }
        let external = changed(|v| v["buffers"][0]["uri"] = json!("other.bin"));
        assert!(instances::load(Sample::File, &external).is_err());
        let lines = changed(|v| v["meshes"][0]["primitives"][0]["mode"] = json!(1));
        assert!(instances::load(Sample::File, &lines).is_err());
    }
}
