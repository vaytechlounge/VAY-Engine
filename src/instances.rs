//! Shared static GLB reader for bundled samples and small local files.
use super::{Mat4, Object, Quat, Sample, Scene, Shape, Triangle, Vec3};
use gltf::accessor::{DataType, Dimensions};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

const TRIANGLES: usize = 32_768;
const RANGE: &str = "Invalid mesh data or buffer range";

pub(super) fn load(sample: Sample, bytes: &[u8]) -> Result<Scene, &'static str> {
    if bytes.len() < 12 || !bytes.starts_with(b"glTF") {
        return Err("Expected a binary glTF (.glb) file");
    }
    if bytes[8..12] != (bytes.len() as u32).to_le_bytes() {
        return Err("Incomplete GLB or incorrect file length");
    }
    let glb = gltf::binary::Glb::from_slice(bytes).map_err(|_| "Invalid GLB 2.0 chunks")?;
    let bin = glb.bin.as_deref().ok_or("Missing embedded geometry")?;
    if glb.json.len() > 1024 * 1024 {
        return Err("GLB metadata exceeds 1 MiB");
    }
    let root: gltf::json::Root =
        serde_json::from_slice(&glb.json).map_err(|_| "Invalid glTF metadata")?;
    // gltf-json 1.4's POSITION validation looks up the accessor by index.
    // Check references first, before calling the library's validation hooks.
    for p in root.meshes.iter().flat_map(|m| &m.primitives) {
        if p.attributes
            .values()
            .any(|i| i.value() >= root.accessors.len())
        {
            return Err(RANGE);
        }
    }
    if root.asset.version != "2.0"
        || !root.extensions_required.is_empty()
        || !root.animations.is_empty()
        || !root.skins.is_empty()
    {
        return Err("Use a static glTF 2.0 mesh without required extensions");
    }
    if root.nodes.len() > 512 {
        return Err("Preview limit is 512 nodes");
    }
    let doc = gltf::Document::from_json(root).map_err(|_| "Invalid glTF structure")?;
    let mut buffers = doc.buffers();
    let buffer = buffers.next().ok_or(RANGE)?;
    if buffers.next().is_some() || !matches!(buffer.source(), gltf::buffer::Source::Bin) {
        return Err("Use one embedded buffer");
    }
    let bin = bin.get(..buffer.length()).ok_or(RANGE)?;
    let scene = doc
        .default_scene()
        .or_else(|| doc.scenes().next())
        .ok_or("No scene in GLB")?;
    let mut model = Model {
        bin,
        seen: HashSet::new(),
        meshes: HashMap::new(),
        objects: Vec::new(),
        remaining: TRIANGLES,
        vertices: TRIANGLES * 3,
    };
    for node in scene.nodes() {
        model.visit(node, Mat4::IDENTITY, "", 0)?;
    }
    if model.objects.is_empty() {
        return Err("No triangle meshes in this scene");
    }
    Ok(Scene {
        objects: model.objects,
        selected: 0,
        sample,
        camera: sample.camera(),
        history: Default::default(),
    })
}

// Validate before the typed iterators calculate offsets, strides and counts.
fn check(a: &gltf::Accessor<'_>, bytes: usize, budget: usize) -> Result<(), &'static str> {
    let view = a.view().ok_or(RANGE)?;
    let stride = view.stride().unwrap_or(a.size());
    if a.sparse().is_some()
        || a.normalized()
        || a.count() == 0
        || a.count() > budget
        || stride < a.size()
        || stride > 252
        || view.offset() > bytes
        || view.length() > bytes - view.offset()
        || a.offset() > view.length()
        || (a.count() - 1) * stride + a.size() > view.length() - a.offset()
    {
        return Err(RANGE);
    }
    Ok(())
}

struct Model<'a> {
    bin: &'a [u8],
    seen: HashSet<usize>,
    meshes: HashMap<usize, Arc<[Triangle]>>,
    objects: Vec<Object>,
    remaining: usize,
    vertices: usize,
}

impl Model<'_> {
    fn geometry(&mut self, mesh: gltf::Mesh<'_>) -> Result<Arc<[Triangle]>, &'static str> {
        if let Some(data) = self.meshes.get(&mesh.index()) {
            return Ok(data.clone());
        }
        let mut triangles = Vec::new();
        for p in mesh.primitives() {
            if p.mode() != gltf::mesh::Mode::Triangles || p.morph_targets().next().is_some() {
                return Err("Use static triangle lists without morph targets");
            }
            let positions = p.get(&gltf::Semantic::Positions).ok_or(RANGE)?;
            if positions.data_type() != DataType::F32 || positions.dimensions() != Dimensions::Vec3
            {
                return Err("Expected floating-point XYZ positions");
            }
            check(&positions, self.bin.len(), self.vertices)?;
            self.vertices -= positions.count();
            let reader = p.reader(|_| Some(self.bin));
            let points: Vec<_> = reader
                .read_positions()
                .ok_or(RANGE)?
                .map(Vec3::from)
                .collect();
            if points.iter().any(|p| !p.is_finite()) {
                return Err(RANGE);
            }
            let limit = (self.remaining - triangles.len()) * 3;
            let indices: Vec<_> = if let Some(a) = p.indices() {
                if !matches!(a.data_type(), DataType::U8 | DataType::U16 | DataType::U32)
                    || a.dimensions() != Dimensions::Scalar
                {
                    return Err(RANGE);
                }
                check(&a, self.bin.len(), limit)?;
                reader.read_indices().ok_or(RANGE)?.into_u32().collect()
            } else {
                (0..points.len() as u32).collect()
            };
            if indices.len() > limit
                || indices.len() % 3 != 0
                || indices.iter().any(|&i| i as usize >= points.len())
            {
                return Err("Invalid triangle indices or too many triangles");
            }
            triangles.extend(
                indices
                    .chunks_exact(3)
                    .map(|i| [i[0], i[1], i[2]].map(|j| points[j as usize])),
            );
        }
        if triangles.is_empty() {
            return Err("Empty mesh");
        }
        Ok(self
            .meshes
            .entry(mesh.index())
            .or_insert_with(|| triangles.into())
            .clone())
    }

    // Keep the complete ancestor matrix. A rotation under nonuniform scale
    // can introduce shear, which a decomposed world transform would lose.
    fn visit(
        &mut self,
        node: gltf::Node<'_>,
        parent: Mat4,
        path: &str,
        depth: usize,
    ) -> Result<(), &'static str> {
        if depth >= 32 || !self.seen.insert(node.index()) {
            return Err("Repeated node or hierarchy deeper than 32 levels");
        }
        let name = match node.name().filter(|s| !s.trim().is_empty()) {
            Some(s) => s.chars().take(64).collect(),
            None => format!("Node {}", node.index()),
        };
        let path = if path.is_empty() {
            name.clone()
        } else {
            format!("{path} / {name}")
        };
        let local = Mat4::from_cols_array_2d(&node.transform().matrix());
        let world = parent * local;
        if !world.is_finite() || !world.determinant().is_finite() || world.determinant() == 0. {
            return Err("Invalid or singular node transform");
        }
        if let Some(mesh) = node.mesh() {
            if node.children().next().is_some() {
                return Err("Put meshes on leaf nodes so local edits stay independent");
            }
            let triangles = self.geometry(mesh)?;
            self.remaining = self
                .remaining
                .checked_sub(triangles.len())
                .ok_or("Preview limit is 32,768 triangles including instances")?;
            let (t, r, s) = node.transform().decomposed();
            let rotation = Quat::from_array(r);
            let pos = Vec3::from(t);
            let scale = Vec3::from(s);
            if !rotation.is_normalized()
                || !pos.is_finite()
                || !scale.is_finite()
                || scale.min_element() < 0.05
                || scale.max_element() > 10.
                || pos.abs().max_element() > 20.
                || !local.abs_diff_eq(
                    Mat4::from_scale_rotation_translation(scale, rotation, pos),
                    1e-4,
                )
            {
                return Err("Mesh transform outside the preview’s editable range");
            }
            let (x, y, z) = rotation.to_euler(glam::EulerRot::XYZ);
            self.objects.push(Object {
                id: node.index(),
                path: path.clone(),
                parent,
                shape: Shape::Mesh(triangles),
                pos,
                scale,
                rot: Vec3::new(x, y, z).map(|a| if a == 0. { 0. } else { a.to_degrees() }),
                color: if name == "Copper" {
                    Vec3::new(1., 0.53, 0.22)
                } else {
                    Vec3::new(0.16, 0.85, 0.78)
                },
                name,
            });
        }
        for child in node.children() {
            self.visit(child, world, &path, depth + 1)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_rotation_then_scale_preserves_shear_and_sibling() {
        let scene = Sample::Nested.scene();
        let [rear, front] = &scene.objects[..] else {
            panic!("expected two crystal nodes");
        };
        assert_eq!(front.path, "Stretch / Pivot / Copper");
        assert_eq!(rear.path, "Rear pivot / Teal");
        assert_eq!(
            rear.triangles(),
            Sample::Instances.scene().objects[0].triangles()
        );
        let (Shape::Mesh(a), Shape::Mesh(b)) = (&rear.shape, &front.shape) else {
            panic!("expected shared geometry");
        };
        assert!(Arc::ptr_eq(a, b));

        // Independent point-by-point oracle. Rotating *after* stretching or
        // dropping the shear during a world TRS decomposition changes the tips.
        let pivot = Quat::from_rotation_z(35_f32.to_radians());
        let spin = Quat::from_rotation_y(21_f32.to_radians());
        let expected = |p: Vec3| {
            let local = Vec3::new(0.25, 0., 0.) + spin * p;
            let rotated = Vec3::new(-0.65, -0.35, 1.) + pivot * local;
            Vec3::new(0.05, 0.04, 0.) + Vec3::new(1.35, 0.72, 1.1) * rotated
        };
        for (vertex, world) in b
            .iter()
            .flatten()
            .zip(front.triangles().into_iter().flatten())
        {
            assert!(world.abs_diff_eq(expected(*vertex), 1e-5));
        }
    }

    #[test]
    fn nested_frame_pick_and_undo_with_teal_selected() {
        let mut scene = Sample::Nested.scene();
        let view = scene.camera.matrix(1.);
        let copper = scene.pick(view, 0., 0.).unwrap();
        scene.selected = copper;
        let object = &scene.objects[copper];
        assert_eq!(object.id, 3);
        let before = object.transform();
        let rendered = object.triangles();
        for aspect in [0.55, 1., 1.9] {
            scene.camera.frame(object, aspect);
            let m = scene.camera.matrix(aspect);
            assert!(scene
                .camera
                .target
                .abs_diff_eq(Vec3::new(-0.5510362, -0.1087562, 1.1), 1e-5));
            assert_eq!(scene.pick(m, 0., 0.), Some(copper));
            for vertex in rendered.iter().flatten() {
                let p = m.project_point3(*vertex);
                assert!(p.x.abs() < 1. && p.y.abs() < 1. && (0.0..1.0).contains(&p.z));
            }
        }
        scene.reset_camera();
        scene.objects[copper].pos.x = 2.5;
        let moved = scene.objects[copper].transform();
        scene.history.edit(before, moved, false);
        let teal = scene.pick(view, 0., 0.).unwrap();
        scene.selected = teal;
        assert_eq!(scene.objects[teal].id, 1);
        let neighbor = scene.objects[teal].transform();
        scene.undo();
        assert_eq!(scene.selected, teal);
        assert_eq!(scene.objects[teal].transform(), neighbor);
        assert_eq!(scene.objects[copper].transform(), before);
        assert_eq!(scene.objects[copper].triangles(), rendered);
        assert_eq!(scene.pick(view, 0., 0.), Some(copper));
        scene.redo();
        assert_eq!(scene.selected, teal);
        assert_eq!(scene.objects[copper].transform(), moved);
        assert_eq!(scene.pick(view, 0., 0.), Some(teal));
    }

    #[test]
    fn one_mesh_two_parents_pick_frame_move_and_undo() {
        let mut s = Sample::Instances.scene();
        assert_eq!(s.objects.len(), 2);
        let [rear, front] = &s.objects[..] else {
            unreachable!()
        };
        let (Shape::Mesh(a), Shape::Mesh(b)) = (&rear.shape, &front.shape) else {
            unreachable!()
        };
        assert!(Arc::ptr_eq(a, b));
        assert_eq!(a.len(), 80);
        assert_ne!(rear.parent, front.parent);
        let rear_world = rear.triangles();
        let front_world = front.triangles();
        let before = front.transform();
        let center = front.parent.transform_point3(front.pos);
        assert!(center.abs_diff_eq(Vec3::new(-0.54769, -0.07062, 1.15), 0.0001));
        for aspect in [0.5, 1., 2.] {
            assert_eq!(s.pick(s.camera.matrix(aspect), 0., 0.), Some(1));
        }
        s.selected = 1;
        s.camera.frame(&s.objects[s.selected], 0.65);
        assert_eq!(s.camera.target, center);
        let m = s.camera.matrix(0.65);
        for v in front_world.iter().flatten() {
            let p = m.project_point3(*v);
            assert!(p.x.abs() < 1. && p.y.abs() < 1. && (0.0..1.0).contains(&p.z));
        }
        let m = s.sample.camera().matrix(1.);
        s.objects[1].pos.x = 4.;
        s.history.record(before);
        assert_eq!(s.pick(m, 0., 0.), Some(0));
        assert_eq!(s.objects[0].triangles(), rear_world);
        // Editing must follow the node even if selection and draw order change.
        s.objects.swap(0, 1);
        s.undo();
        assert_eq!(s.objects[0].triangles(), front_world);
        assert_eq!(s.objects[1].triangles(), rear_world);
        assert_eq!(s.pick(m, 0., 0.), Some(0));
        s.redo();
        assert_eq!(s.pick(m, 0., 0.), Some(1));
        assert_eq!(s.objects[1].triangles(), rear_world);
    }
}
