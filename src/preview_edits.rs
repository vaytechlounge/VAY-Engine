//! Store local transforms only. Mesh data and parent matrices always come
//! from the versioned built-in scene, never from the snapshot.
use super::{Object, OrbitCamera, Scene};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs,
    io::{self, Read, Write},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum Sample {
    Primitives,
    Instances,
    Nested,
    #[serde(skip)]
    File,
}

impl Sample {
    pub(super) fn scene(self) -> Scene {
        match self {
            Self::Primitives => Scene::default(),
            Self::Instances => {
                super::instances::load(self, include_bytes!("../docs/instances.glb"))
                    .expect("valid bundled instances")
            }
            Self::Nested => super::instances::load(self, include_bytes!("../docs/nested.glb"))
                .expect("valid bundled nested scene"),
            Self::File => unreachable!("the file slot always has a loaded scene"),
        }
    }

    pub(super) fn camera(self) -> OrbitCamera {
        match self {
            Self::Primitives => OrbitCamera::default(),
            Self::Instances | Self::Nested | Self::File => OrbitCamera {
                yaw: 0.,
                pitch: 0.12,
                distance: 6.,
                ..Default::default()
            },
        }
    }

    pub(super) fn path(self) -> Option<&'static Path> {
        Some(Path::new(match self {
            Self::Primitives => ".vay-preview/primitives.json",
            Self::Instances => ".vay-preview/instances.json",
            Self::Nested => ".vay-preview/nested.json",
            Self::File => return None,
        }))
    }
}

#[derive(Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
pub(super) struct Transform {
    id: usize,
    position: [f32; 3],
    rotation: [f32; 3],
    scale: [f32; 3],
}

impl Object {
    pub(super) fn transform(&self) -> Transform {
        Transform {
            id: self.id,
            position: self.pos.into(),
            rotation: self.rot.into(),
            scale: self.scale.into(),
        }
    }

    fn apply(&mut self, t: Transform) {
        self.pos = t.position.into();
        self.rot = t.rotation.into();
        self.scale = t.scale.into();
    }
}

#[derive(Default, Clone)]
pub(super) struct History {
    undo: VecDeque<Transform>,
    redo: Vec<Transform>,
    pending: Option<Transform>,
}

impl History {
    pub(super) fn record(&mut self, old: Transform) {
        if self.undo.len() == 64 {
            self.undo.pop_front();
        }
        self.undo.push_back(old);
        self.redo.clear();
    }

    // Commit a continuous drag or text edit once, including its last frame.
    pub(super) fn edit(&mut self, before: Transform, after: Transform, active: bool) {
        let start = self.pending.take().unwrap_or(before);
        if active {
            self.pending = Some(start);
        } else if start != after {
            self.record(start);
        }
    }

    pub(super) fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub(super) fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    version: u32,
    sample: Sample,
    selected: usize,
    objects: Vec<Transform>,
}

pub(super) fn save_json(path: &Path, snapshot: &impl Serialize) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(snapshot)?;
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::File::create_new(&tmp)?;
    let written = f.write_all(&bytes).and_then(|_| f.sync_all());
    drop(f);
    let result = written.and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

impl Scene {
    fn restore(&mut self, change: Transform) -> Transform {
        let object = self
            .objects
            .iter_mut()
            .find(|o| o.id == change.id)
            .expect("history belongs to this scene");
        let previous = object.transform();
        object.apply(change);
        previous
    }

    pub(super) fn undo(&mut self) {
        if let Some(t) = self.history.undo.pop_back() {
            let current = self.restore(t);
            self.history.redo.push(current);
        }
    }

    pub(super) fn redo(&mut self) {
        if let Some(t) = self.history.redo.pop() {
            let current = self.restore(t);
            self.history.undo.push_back(current);
        }
    }

    pub(super) fn save(&self, path: &Path) -> io::Result<()> {
        let snapshot = Snapshot {
            version: 1,
            sample: self.sample,
            selected: self.objects[self.selected].id,
            objects: self.objects.iter().map(Object::transform).collect(),
        };
        save_json(path, &snapshot)
    }

    pub(super) fn reopen(&mut self, path: &Path) -> io::Result<()> {
        let mut data = Vec::new();
        fs::File::open(path)?.take(16385).read_to_end(&mut data)?;
        let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Invalid preview snapshot");
        if data.len() > 16384 {
            return Err(invalid());
        }
        let saved: Snapshot = serde_json::from_slice(&data)?;
        if saved.version != 1
            || saved.sample != self.sample
            || saved.objects.len() != self.objects.len()
        {
            return Err(invalid());
        }
        // Reject duplicate or unknown IDs and invalid values before applying any change.
        let mut scene = self.sample.scene();
        scene.selected = scene
            .objects
            .iter()
            .position(|o| o.id == saved.selected)
            .ok_or_else(invalid)?;
        for o in &mut scene.objects {
            let t = saved
                .objects
                .iter()
                .find(|t| t.id == o.id)
                .ok_or_else(invalid)?;
            if !t.position.iter().all(|x| (-20.0..=20.0).contains(x))
                || !t.rotation.iter().all(|x| (-360.0..=360.0).contains(x))
                || !t.scale.iter().all(|x| (0.05..=10.0).contains(x))
            {
                return Err(invalid());
            }
            o.apply(*t);
        }
        *self = scene;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_drag_one_undo_and_branching_discards_redo() {
        let mut s = Sample::Instances.scene();
        let start = s.objects[1].transform();
        for x in 1..5 {
            let o = &mut s.objects[1];
            let before = o.transform();
            o.pos.x = x as f32;
            s.history.edit(before, o.transform(), x < 4);
        }
        s.undo();
        assert_eq!(s.objects[1].transform(), start);
        assert!(!s.history.can_undo());
        s.redo();
        assert_eq!(s.objects[1].pos.x, 4.);
        s.undo();
        s.objects[1].rot.z = 23.;
        s.history.edit(start, s.objects[1].transform(), false);
        assert!(!s.history.can_redo());
    }

    #[test]
    fn snapshots_follow_ids_and_reject_invalid_files_without_losing_edits() {
        let dir = std::env::temp_dir().join(format!("vay-preview-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("scene.json");
        for sample in [Sample::Primitives, Sample::Instances, Sample::Nested] {
            let mut s = sample.scene();
            s.objects.swap(0, 1);
            s.objects[0].scale.x = 1.5;
            s.objects[0].pos.y = -3.;
            let before = s.objects[0].transform();
            s.save(&path).unwrap();
            let mut loaded = sample.scene();
            loaded.reopen(&path).unwrap();
            assert_eq!(loaded.selected, 1);
            assert_eq!(loaded.objects[1].transform(), before);
            let neighbor = loaded.objects[0].transform();
            loaded.objects[1].rot.y = 15.;
            loaded.history.record(before);
            loaded.undo();
            assert_eq!(loaded.objects[1].transform(), before);
            assert_eq!(loaded.objects[0].transform(), neighbor);
            loaded.objects[0].pos.x = 7.;
            let bytes = fs::read(&path).unwrap();
            for case in 0..6 {
                let mut v: Snapshot = serde_json::from_slice(&bytes).unwrap();
                match case {
                    0 => v.objects[1].id = v.objects[0].id,
                    1 => v.objects[0].scale[0] = 0.,
                    2 => v.version = 2,
                    3 => v.selected = 999,
                    4 => v.objects.clear(),
                    _ => v.objects[0].rotation[0] = 400.,
                }
                fs::write(&path, serde_json::to_vec(&v).unwrap()).unwrap();
                assert!(loaded.reopen(&path).is_err());
                assert_eq!(loaded.objects[0].pos.x, 7.);
            }
            for bad in [b"{".to_vec(), vec![b' '; 16385]] {
                fs::write(&path, bad).unwrap();
                assert!(loaded.reopen(&path).is_err());
                assert_eq!(loaded.objects[0].pos.x, 7.);
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
