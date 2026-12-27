//! 3D preview. Its samples and snapshots are independent of the 2D workspace.
#[path = "instances.rs"]
mod instances;
#[path = "open_glb.rs"]
mod open_glb;
#[path = "playground.rs"]
mod playground;
#[path = "preview_edits.rs"]
mod preview_edits;
use eframe::{egui, egui_wgpu::RenderState, wgpu};
use glam::{Mat4, Quat, Vec3};
use preview_edits::{History, Sample};
use std::f32::consts::{PI, TAU};

/// Exercise the embedded scene in packaged builds without creating a GPU device.
pub fn check_instances() -> Result<(), &'static str> {
    for sample in [Sample::Instances, Sample::Nested] {
        check_overlap(sample.scene())?;
    }
    Ok(())
}

fn check_overlap(mut s: Scene) -> Result<(), &'static str> {
    let view = s.camera.matrix(1.);
    let front = s
        .pick(view, 0., 0.)
        .ok_or("3D preview missed both instances")?;
    if s.objects[front].name != "Copper" {
        return Err("3D preview picked the rear instance");
    }
    s.selected = front;
    let before = s.objects[front].transform();
    s.camera.frame(&s.objects[front], 1.);
    if s.pick(s.camera.matrix(1.), 0., 0.) != Some(front) {
        return Err("3D preview lost the framed instance");
    }
    s.reset_camera();
    s.history.record(before);
    s.objects[front].pos.x = 4.;
    let rear = s
        .pick(view, 0., 0.)
        .ok_or("3D preview lost the rear instance")?;
    s.selected = rear;
    let neighbor = s.objects[rear].transform();
    s.undo();
    if rear == front
        || s.selected != rear
        || s.objects[front].transform() != before
        || s.objects[rear].transform() != neighbor
        || s.pick(view, 0., 0.) != Some(front)
    {
        return Err("3D preview failed to move and restore the front instance");
    }
    Ok(())
}

#[derive(Clone)]
enum Shape {
    Cube,
    Sphere,
    Plane,
    Mesh(std::sync::Arc<[Triangle]>),
}
#[derive(Clone)]
struct Object {
    id: usize,
    name: String,
    path: String,
    parent: Mat4,
    shape: Shape,
    pos: Vec3,
    rot: Vec3,
    scale: Vec3,
    color: Vec3,
}
type Triangle = [Vec3; 3];
impl Object {
    fn triangles(&self) -> Vec<Triangle> {
        let mut tris = Vec::new();
        let mut quad = |a, b, c, d| {
            tris.push([a, b, c]);
            tris.push([a, c, d]);
        };
        match &self.shape {
            Shape::Mesh(data) => tris.extend_from_slice(data),
            Shape::Cube => {
                for n in [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z] {
                    let u = if n.x.abs() > 0.5 { Vec3::Y } else { Vec3::X };
                    let v = n.cross(u);
                    quad(n - u - v, n + u - v, n + u + v, n - u + v);
                }
            }
            Shape::Plane => quad(
                Vec3::new(-1., 0., 1.),
                Vec3::new(1., 0., 1.),
                Vec3::new(1., 0., -1.),
                Vec3::new(-1., 0., -1.),
            ),
            Shape::Sphere => {
                let point = |i, j| {
                    let a = i as f32 * TAU / 32.;
                    let b = j as f32 * PI / 20. - PI / 2.;
                    Vec3::new(b.cos() * a.cos(), b.sin(), b.cos() * a.sin())
                };
                for i in 0..32 {
                    for j in 0..20 {
                        quad(
                            point(i, j),
                            point(i, j + 1),
                            point(i + 1, j + 1),
                            point(i + 1, j),
                        );
                    }
                }
            }
        }
        let r = self.rot * (PI / 180.);
        let m = self.parent
            * Mat4::from_scale_rotation_translation(
                self.scale,
                Quat::from_euler(glam::EulerRot::XYZ, r.x, r.y, r.z),
                self.pos,
            );
        for tri in &mut tris {
            *tri = tri.map(|p| m.transform_point3(p));
        }
        tris
    }
}
#[derive(Clone)]
struct Scene {
    sample: Sample,
    history: History,
    objects: Vec<Object>,
    selected: usize,
    camera: OrbitCamera,
}

#[derive(Clone, Debug, PartialEq)]
struct OrbitCamera {
    target: Vec3,
    yaw: f32,
    pitch: f32,
    distance: f32,
}
impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::ZERO,
            yaw: 0.4,
            pitch: 0.38,
            distance: 9.,
        }
    }
}

impl Default for Scene {
    fn default() -> Self {
        let obj = |id, name: &str, shape, pos, scale, color| Object {
            id,
            name: name.into(),
            path: String::new(),
            parent: Mat4::IDENTITY,
            shape,
            pos,
            scale,
            rot: Vec3::ZERO,
            color,
        };
        Self {
            sample: Sample::Primitives,
            history: History::default(),
            objects: vec![
                obj(
                    0,
                    "Copper",
                    Shape::Cube,
                    Vec3::new(-0.6, 0., 0.9),
                    Vec3::ONE,
                    Vec3::new(1., 0.53, 0.22),
                ),
                obj(
                    1,
                    "Teal",
                    Shape::Cube,
                    Vec3::new(-0.2, 0., -1.3),
                    Vec3::ONE,
                    Vec3::new(0.16, 0.85, 0.78),
                ),
                obj(
                    2,
                    "Sphere",
                    Shape::Sphere,
                    Vec3::new(2., -0.15, 0.8),
                    Vec3::splat(0.85),
                    Vec3::new(0.5, 0.63, 1.),
                ),
                obj(
                    3,
                    "Ground",
                    Shape::Plane,
                    -Vec3::Y,
                    Vec3::splat(5.),
                    Vec3::new(0.22, 0.29, 0.38),
                ),
            ],
            selected: 0,
            camera: OrbitCamera::default(),
        }
    }
}
impl OrbitCamera {
    const FOV_Y: f32 = PI / 4.;
    const MAX_DISTANCE: f32 = 80.;

    fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch)
    }
    fn matrix(&self, aspect: f32) -> Mat4 {
        let eye = self.target + self.rotation() * Vec3::Z * self.distance;
        Mat4::perspective_rh(Self::FOV_Y, aspect, 0.05, 400.)
            * Mat4::look_at_rh(eye, self.target, Vec3::Y)
    }
    // The image fills this logical rect even when the GPU target is rounded or capped.
    fn viewport_matrix(&self, rect: egui::Rect) -> Mat4 {
        self.matrix(rect.aspect_ratio())
    }
    fn frame(&mut self, object: &Object, aspect: f32) {
        self.target = object.parent.transform_point3(object.pos);
        let inverse = self.rotation().inverse();
        let tan_half_fov = (Self::FOV_Y * 0.5).tan();
        // Fit the transformed mesh at the current orbit angle. Each vertex
        // needs enough depth for both axes, with a little space at the edges.
        let mut distance = 1.0_f32;
        for vertex in object.triangles().into_iter().flatten() {
            let p = inverse * (vertex - self.target);
            let extent = (p.x.abs() / aspect).max(p.y.abs());
            distance = distance.max(p.z + (1.1 * extent / tan_half_fov).max(0.1));
        }
        self.distance = distance.min(Self::MAX_DISTANCE);
    }
}

impl Scene {
    fn reset_camera(&mut self) {
        self.camera = self.sample.camera();
    }
    fn pick_at(&self, m: Mat4, rect: egui::Rect, point: egui::Pos2) -> Option<usize> {
        let uv = (point - rect.min) / rect.size();
        self.pick(m, 2. * uv.x - 1., 1. - 2. * uv.y)
    }
    fn pick(&self, m: Mat4, x: f32, y: f32) -> Option<usize> {
        let inv = m.inverse();
        let a = inv.project_point3(Vec3::new(x, y, 0.));
        let dir = (inv.project_point3(Vec3::new(x, y, 1.)) - a).normalize();
        let mut best = None;
        let mut near = f32::INFINITY;
        for (i, o) in self.objects.iter().enumerate() {
            for [p, q, r] in o.triangles() {
                let e = q - p;
                let f = r - p;
                let h = dir.cross(f);
                let det = e.dot(h);
                if det.abs() < 1e-7 {
                    continue;
                }
                let s = a - p;
                let u = s.dot(h) / det;
                let v = dir.dot(s.cross(e)) / det;
                let t = f.dot(s.cross(e)) / det;
                if u >= 0. && v >= 0. && u + v <= 1. && t > 0. && t < near {
                    best = Some(i);
                    near = t;
                }
            }
        }
        best
    }
    fn vertices(&self, m: Mat4) -> Vec<[f32; 7]> {
        self.lit_vertices(m, Vec3::new(-0.4, 0.85, 0.34), 0.45)
    }
    fn lit_vertices(&self, m: Mat4, sun: Vec3, ambient: f32) -> Vec<[f32; 7]> {
        let mut data = Vec::new();
        for (i, o) in self.objects.iter().enumerate() {
            for [a, b, c] in o.triangles() {
                let normal = (b - a).cross(c - a).normalize_or_zero();
                let light = normal.dot(sun).max(0.);
                let color = o.color * (ambient + (1. - ambient) * light)
                    + Vec3::splat(if i == self.selected { 0.09 } else { 0. });
                for p in [a, b, c] {
                    let v = m * p.extend(1.);
                    data.push([v.x, v.y, v.z, v.w, color.x, color.y, color.z]);
                }
            }
        }
        data
    }
}
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
struct Targets {
    size: [u32; 2],
    color: wgpu::Texture,
    depth: wgpu::TextureView,
    vertices: Option<wgpu::Buffer>,
}
impl Targets {
    fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        use wgpu::*;
        let texture = |format, usage| {
            device.create_texture(&TextureDescriptor {
                label: Some("VAY viewport"),
                size: Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let color = texture(
            COLOR,
            TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC,
        );
        let depth =
            texture(DEPTH, TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        Self {
            size,
            color,
            depth,
            vertices: None,
        }
    }
    fn draw(
        &mut self,
        d: &wgpu::Device,
        q: &wgpu::Queue,
        pipeline: &wgpu::RenderPipeline,
        data: &[[f32; 7]],
    ) {
        use wgpu::*;
        let bytes = bytemuck::cast_slice(data);
        let required = bytes.len() as u64;
        if self
            .vertices
            .as_ref()
            .is_some_and(|buf| buf.size() < required)
        {
            self.vertices = None;
        }
        let buf = self.vertices.get_or_insert_with(|| {
            d.create_buffer(&BufferDescriptor {
                label: Some("VAY preview vertices"),
                size: required.max(4).next_power_of_two(),
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        q.write_buffer(buf, 0, bytes);
        let mut encoder = d.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &self.color.create_view(&Default::default()),
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color {
                            r: 0.045,
                            g: 0.075,
                            b: 0.135,
                            a: 1.,
                        }),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, buf.slice(..));
            pass.draw(0..data.len() as u32, 0..1);
        }
        q.submit([encoder.finish()]);
    }
}
fn pipeline(d: &wgpu::Device) -> wgpu::RenderPipeline {
    use wgpu::*;
    let shader = d.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(
            r#"
struct Vertex { @builtin(position) pos: vec4f, @location(0) color: vec3f }
@vertex fn vs(@location(0) pos: vec4f, @location(1) color: vec3f) -> Vertex {
    return Vertex(pos, color);
}
@fragment fn fs(v: Vertex) -> @location(0) vec4f {
    return vec4f(v.color, 1.0);
}"#
            .into(),
        ),
    });
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("VAY 3D"),
        layout: None,
        vertex: VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[VertexBufferLayout {
                array_stride: 28,
                step_mode: VertexStepMode::Vertex,
                attributes: &vertex_attr_array![0=>Float32x4,1=>Float32x3],
            }],
        },
        primitive: Default::default(),
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: true,
            depth_compare: CompareFunction::Less,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(COLOR.into())],
        }),
        multiview: None,
        cache: None,
    })
}
#[derive(Default)]
pub struct Preview {
    active: bool,
    scene: Scene,
    inactive: Vec<Scene>,
    status: String,
    files: open_glb::Files,
    game: Option<playground::Playground>,
    gpu: Option<(wgpu::RenderPipeline, Targets, egui::TextureId)>,
}
impl Preview {
    fn switch_sample(&mut self, next: Sample) {
        if self.scene.sample == next {
            return;
        }
        if let Some(scene) = self.inactive.iter_mut().find(|s| s.sample == next) {
            std::mem::swap(&mut self.scene, scene);
        } else if next != Sample::File {
            self.inactive
                .push(std::mem::replace(&mut self.scene, next.scene()));
        }
        self.status.clear();
    }

    pub fn show(&mut self, ctx: &egui::Context, frame: &eframe::Frame) -> bool {
        let Some(rs) = frame.wgpu_render_state() else {
            return false;
        };
        egui::TopBottomPanel::top("workspace mode").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.active, false, "2D");
                ui.selectable_value(&mut self.active, true, "3D Preview");
                if self.active {
                    ui.separator();
                    if ui
                        .selectable_label(self.game.is_some(), "Playground")
                        .clicked()
                    {
                        self.game = if self.game.is_some() {
                            None
                        } else {
                            Some(Default::default())
                        };
                    }
                    if self.game.is_some() {
                        if ui.button("Back to scene").clicked() {
                            self.game = None;
                        }
                        return;
                    }
                    let mut next = self.scene.sample;
                    ui.selectable_value(&mut next, Sample::Primitives, "Primitives");
                    ui.selectable_value(&mut next, Sample::Instances, "glTF instances");
                    ui.selectable_value(&mut next, Sample::Nested, "Nested");
                    if self.files.current.is_some() {
                        ui.selectable_value(&mut next, Sample::File, "File");
                    }
                    self.switch_sample(next);
                    ui.separator();
                    self.file_ui(ui);
                    if let Some(path) = self.scene.sample.path() {
                        let s = &mut self.scene;
                        if ui
                            .button("Save")
                            .on_hover_text(format!("Replace {}", path.display()))
                            .clicked()
                        {
                            self.status = match s.save(path) {
                                Ok(()) => format!("Saved {}", path.display()),
                                Err(e) => format!("Save failed: {e}"),
                            };
                        }
                        if ui
                            .button("Reopen")
                            .on_hover_text("Replace this preview with its saved transforms")
                            .clicked()
                        {
                            self.status = match s.reopen(path) {
                                Ok(()) => "Reopened".into(),
                                Err(e) => format!("Reopen failed: {e}"),
                            };
                        }
                    } else {
                        self.file_label(ui);
                    }
                }
            });
        });
        if !self.active {
            self.game = None;
            if let Some((_, _, id)) = self.gpu.take() {
                rs.renderer.write().free_texture(&id);
            }
            return false;
        }
        if let Some(game) = &mut self.game {
            game.panel(ctx);
            egui::CentralPanel::default().show(ctx, |ui| self.viewport(ui, rs, false));
            return true;
        }
        let original = self.files.current.as_ref().map(|f| &f.original);
        let s = &mut self.scene;
        let mut frame_selected = false;
        egui::SidePanel::left("preview inspector")
            .default_width(235.)
            .resizable(true)
            .show(ctx, |ui| {
                if ui.available_height() < 460. {
                    ui.spacing_mut().item_spacing.y = 4.;
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading("Scene");
                        if ui
                            .add_enabled(s.history.can_undo(), egui::Button::new("Undo"))
                            .clicked()
                        {
                            s.undo();
                            self.status.clear();
                        }
                        if ui
                            .add_enabled(s.history.can_redo(), egui::Button::new("Redo"))
                            .clicked()
                        {
                            s.redo();
                            self.status.clear();
                        }
                    });
                    if !self.status.is_empty() {
                        if self.status.contains("failed:") {
                            ui.colored_label(egui::Color32::LIGHT_RED, &self.status);
                        } else {
                            ui.label(&self.status);
                        }
                    }
                    if s.objects.len() > 6 {
                        egui::ComboBox::from_id_salt("Object")
                            .selected_text(&s.objects[s.selected].name)
                            .show_ui(ui, |ui| {
                                for (i, o) in s.objects.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut s.selected,
                                        i,
                                        format!("#{}  {}", o.id, o.name),
                                    );
                                }
                            });
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            for (i, o) in s.objects.iter().enumerate() {
                                ui.selectable_value(&mut s.selected, i, &o.name);
                            }
                        });
                    }
                    ui.separator();
                    let o = &mut s.objects[s.selected];
                    if s.sample != Sample::Primitives {
                        ui.label(&o.path);
                        ui.heading(format!("Local transform  ·  #{}", o.id));
                    } else {
                        ui.heading("Transform");
                    }
                    let before = o.transform();
                    let mut dragging = false;
                    for (label, v, range) in [
                        ("Position", &mut o.pos, -20.0..=20.0),
                        ("Rotation (degrees)", &mut o.rot, -360.0..=360.0),
                        ("Scale", &mut o.scale, 0.05..=10.0),
                    ] {
                        ui.label(label);
                        ui.horizontal(|ui| {
                            for (axis, value) in
                                ["X ", "Y ", "Z "].into_iter().zip(v.as_mut().iter_mut())
                            {
                                let response = ui.add(
                                    egui::DragValue::new(value)
                                        .prefix(axis)
                                        .speed(0.05)
                                        .range(range.clone())
                                        .update_while_editing(false),
                                );
                                dragging |= response.dragged();
                            }
                        });
                    }
                    if before != o.transform() {
                        self.status.clear();
                    }
                    s.history.edit(before, o.transform(), dragging);
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        frame_selected = ui.button("Frame selected").clicked();
                        if ui.button("Reset camera").clicked() {
                            if let (Sample::File, Some(file)) = (s.sample, original) {
                                s.camera = file.camera.clone();
                            } else {
                                s.reset_camera();
                            }
                        }
                    });
                    if ui.button("Reset scene and camera").clicked() {
                        *s = match (s.sample, original) {
                            (Sample::File, Some(file)) => file.clone(),
                            _ => s.sample.scene(),
                        };
                        self.status.clear();
                    }
                    ui.label("Drag to orbit. Right drag to pan. Scroll to zoom. Click to select.");
                });
            });
        egui::CentralPanel::default().show(ctx, |ui| self.viewport(ui, rs, frame_selected));
        true
    }
    fn viewport(&mut self, ui: &mut egui::Ui, rs: &RenderState, frame_selected: bool) {
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        if !rect.is_positive() {
            return;
        }
        let d = &rs.device;
        let pixels = rect.size() * ui.ctx().pixels_per_point();
        let factor =
            (d.limits().max_texture_dimension_2d.min(4096) as f32 / pixels.max_elem()).min(1.);
        let size = [pixels.x, pixels.y].map(|v| (v * factor).round().max(1.) as u32);
        if response.clicked() {
            if let (Some(game), Some(point)) = (&mut self.game, response.interact_pointer_pos()) {
                game.place_at(rect, point);
            }
        }
        let lighting = self.game.as_ref().map(|game| (game.sun(), game.ambient));
        let s = self
            .game
            .as_mut()
            .map_or(&mut self.scene, |game| &mut game.scene);
        let camera = &mut s.camera;
        if frame_selected {
            camera.frame(&s.objects[s.selected], rect.aspect_ratio());
        }
        let delta = response.drag_delta();
        if response.dragged_by(egui::PointerButton::Primary) {
            camera.yaw -= delta.x * 0.01;
            camera.pitch = (camera.pitch + delta.y * 0.01).clamp(-1.52, 1.52);
        }
        if response.dragged_by(egui::PointerButton::Secondary) {
            camera.target +=
                camera.rotation() * Vec3::new(-delta.x, delta.y, 0.) * camera.distance * 0.83
                    / rect.height();
        }
        if response.hovered() {
            camera.distance = (camera.distance
                * (-ui.input(|i| i.smooth_scroll_delta.y) * 0.003).exp())
            .clamp(1., OrbitCamera::MAX_DISTANCE);
        }
        let m = camera.viewport_matrix(rect);
        if lighting.is_none() && response.clicked() {
            if let Some(p) = response.interact_pointer_pos() {
                if let Some(i) = s.pick_at(m, rect, p) {
                    s.selected = i;
                }
            }
        }
        let (pipe, target, id) = self.gpu.get_or_insert_with(|| {
            let target = Targets::new(d, size);
            let id = rs.renderer.write().register_native_texture(
                d,
                &target.color.create_view(&Default::default()),
                wgpu::FilterMode::Linear,
            );
            (pipeline(d), target, id)
        });
        if target.size != size {
            *target = Targets::new(d, size);
            rs.renderer.write().update_egui_texture_from_wgpu_texture(
                d,
                &target.color.create_view(&Default::default()),
                wgpu::FilterMode::Linear,
                *id,
            );
        }
        let vertices = match lighting {
            Some((sun, ambient)) => s.lit_vertices(m, sun, ambient),
            None => s.vertices(m),
        };
        target.draw(d, &rs.queue, pipe, &vertices);
        ui.painter().image(
            *id,
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            egui::Color32::WHITE,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_sample_keeps_edits_and_undo_separate() {
        let mut p = Preview::default();
        p.switch_sample(Sample::Nested);
        let before = p.scene.objects[1].transform();
        p.scene.objects[1].pos.x = 2.5;
        p.scene.history.record(before);
        p.switch_sample(Sample::Instances);
        assert_eq!(p.scene.objects[1].pos.x, 0.25);
        assert!(!p.scene.history.can_undo());
        assert_ne!(p.scene.sample.path(), Sample::Nested.path());
        p.switch_sample(Sample::Primitives);
        p.switch_sample(Sample::Nested);
        assert_eq!(p.scene.objects[1].pos.x, 2.5);
        p.scene.undo();
        assert_eq!(p.scene.objects[1].transform(), before);
    }

    fn overlap(s: &Scene, m: Mat4) -> Vec3 {
        m.project_point3(s.objects[0].pos)
    }
    #[test]
    fn reset_camera_preserves_selection_and_edits() {
        let mut s = Scene::default();
        s.selected = 1;
        s.objects[0].pos.x = 5.;
        s.objects[1].rot.y = 47.;
        s.objects[2].scale = Vec3::new(1.5, 0.5, 2.);
        let transforms = |s: &Scene| {
            s.objects
                .iter()
                .map(|o| (o.pos, o.rot, o.scale))
                .collect::<Vec<_>>()
        };
        let before = transforms(&s);
        s.camera.target = Vec3::new(1., 2., -3.);
        s.camera.yaw = 1.2;
        s.camera.pitch = -0.5;
        s.camera.distance = 4.;
        s.reset_camera();
        assert_eq!(s.camera, OrbitCamera::default());
        assert_eq!(s.selected, 1);
        assert_eq!(transforms(&s), before);
    }

    #[test]
    fn framing_fits_edited_geometry_without_changing_orbit() {
        let mut s = Scene::default();
        s.camera.yaw = -0.75;
        s.camera.pitch = 0.6;
        let angle = s.camera.rotation();
        for object in &mut s.objects {
            object.pos = Vec3::new(12., 3., -5.);
            object.rot = Vec3::new(12., 64., 48.);
            object.scale = Vec3::new(2., 0.5, 1.25);
            for aspect in [0.5, 1., 2.] {
                s.camera.frame(object, aspect);
                assert_eq!(s.camera.target, object.pos);
                assert_eq!(s.camera.rotation(), angle);
                let m = s.camera.matrix(aspect);
                for v in object.triangles().into_iter().flatten() {
                    let p = m.project_point3(v);
                    assert!(p.x.abs() < 1. && p.y.abs() < 1. && (0.0..1.0).contains(&p.z));
                }
            }
        }
    }

    #[test]
    fn picking_near_framed_sphere_edge_after_resize() {
        let mut s = Scene::default();
        let sphere = &mut s.objects[2];
        sphere.pos = Vec3::new(10., 4., 3.);
        let radius = sphere.scale.x;
        for width in [357.25, 641.5, 901.75] {
            let rect =
                egui::Rect::from_min_size(egui::pos2(245.5, 27.25), egui::vec2(width, 479.5));
            s.camera.frame(&s.objects[2], rect.aspect_ratio());
            let m = s.camera.viewport_matrix(rect);
            // The silhouette of a sphere centered on the optical axis is a circle in points.
            let depth = (s.camera.distance.powi(2) - radius.powi(2)).sqrt();
            let edge = rect.height() * 0.5 * radius / (depth * (OrbitCamera::FOV_Y * 0.5).tan());
            for axis in [egui::Vec2::X, egui::Vec2::Y] {
                let point = |fraction: f32| rect.center() + axis * (edge * fraction);
                assert_eq!(s.pick_at(m, rect, point(0.98)), Some(2));
                assert_ne!(s.pick_at(m, rect, point(1.02)), Some(2));
            }
        }
    }
    #[test]
    fn fractional_scaling_keeps_projection_in_points() {
        let s = Scene::default();
        let logical = egui::vec2(641.25, 479.5);
        for scale in [1.25_f32, 1.5] {
            let pixels = logical * scale;
            let rect = egui::Rect::from_min_size(egui::pos2(12., 7.), logical);
            let aspect = logical.x / logical.y;
            assert_ne!(pixels.x.round() / pixels.y.round(), aspect);
            let m = s.camera.viewport_matrix(rect);
            assert_eq!(m, s.camera.matrix(aspect));
            let p = m.project_point3(s.objects[2].pos);
            assert_eq!(s.pick(m, p.x, p.y), Some(2));
        }
    }
    #[test]
    fn picking_tracks_aspect_and_depth() {
        let mut s = Scene::default();
        s.camera.yaw = 0.;
        s.camera.pitch = 0.;
        for aspect in [0.5, 1., 2.] {
            let m = s.camera.matrix(aspect);
            let p = overlap(&s, m);
            assert_eq!(s.pick(m, p.x, p.y), Some(0));
            assert_eq!(s.pick(m, 0., 0.), Some(0));
            let p = m.project_point3(s.objects[2].pos);
            assert_eq!(s.pick(m, p.x, p.y), Some(2));
            assert_eq!(s.pick(m, 0., 0.99), None);
        }
        s.objects[0].pos.x = 5.;
        assert_eq!(s.pick(s.camera.matrix(1.), 0., 0.), Some(1));
    }
    #[test]
    #[ignore = "requires a graphics adapter"]
    fn gpu_depth_readback() {
        use wgpu::*;
        let instance = Instance::default();
        let a = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        eprintln!("{:?}", a.get_info());
        let (d, q) = pollster::block_on(a.request_device(
            &DeviceDescriptor {
                required_limits: Limits::downlevel_defaults(),
                ..Default::default()
            },
            None,
        ))
        .unwrap();
        let pipe = pipeline(&d);
        let cubes = || {
            let mut s = Scene::default();
            s.camera.pitch = 0.;
            s.camera.yaw = 0.;
            s
        };
        let mut framed = Sample::Nested.scene();
        framed.camera.frame(&framed.objects[1], 448. / 480.);
        for (width, mut s, expected) in [
            (640, cubes(), Some("Copper")),
            (960, cubes(), Some("Teal")),
            (832, Scene::default(), None),
            (704, Sample::Instances.scene(), Some("Copper")),
            (768, Sample::Instances.scene(), Some("Teal")),
            (896, Sample::Nested.scene(), Some("Copper")),
            (1024, Sample::Nested.scene(), Some("Teal")),
            (448, framed, Some("Copper")),
            (
                640,
                open_glb::ModelFile::read(std::path::Path::new("docs/nested.glb"))
                    .unwrap()
                    .original,
                Some("Copper"),
            ),
        ] {
            let size = [width, 480];
            let mut target = Targets::new(&d, size);
            let m = s.camera.matrix(width as f32 / 480.);
            if expected == Some("Teal") {
                let index = s.pick(m, 0., 0.).unwrap();
                assert_eq!(s.objects[index].name, "Copper");
                s.objects[index].pos.x = 5.;
            }
            target.draw(&d, &q, &pipe, &s.vertices(m));
            let buf = d.create_buffer(&BufferDescriptor {
                label: None,
                size: (width * 480 * 4) as u64,
                usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut cmd = d.create_command_encoder(&Default::default());
            cmd.copy_texture_to_buffer(
                target.color.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &buf,
                    layout: TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(width * 4),
                        rows_per_image: None,
                    },
                },
                target.color.size(),
            );
            q.submit([cmd.finish()]);
            let slice = buf.slice(..);
            slice.map_async(MapMode::Read, |r| r.unwrap());
            d.poll(Maintain::Wait);
            let data = slice.get_mapped_range();
            let Some(name) = expected else {
                if std::env::var_os("VAY_CAPTURE").is_some() {
                    std::fs::write("target/preview.rgba", &*data).unwrap();
                }
                assert!(data.chunks_exact(4).any(|p| p[0] > 160));
                continue;
            };
            let offset = ((240 * width + width / 2) * 4) as usize;
            let picked = s.pick(m, 0., 0.).unwrap();
            assert_eq!(s.objects[picked].name, name);
            let (red, green) = (data[offset], data[offset + 1]);
            assert_eq!(red > green, name == "Copper");
            assert!(red.max(green) > 80);
            if matches!(s.sample, Sample::Nested | Sample::File) {
                // Compare off-center ray hits with the actual raster. Ignore
                // silhouette pixels where GPU edge rounding can break a tie.
                let visible = |x, y| {
                    let i = ((y * width + x) * 4) as usize;
                    let (r, g) = (data[i], data[i + 1]);
                    (r.max(g) > 80).then_some(if r > g { "Copper" } else { "Teal" })
                };
                let mut hits = 0;
                for y in (12..480).step_by(24) {
                    for x in (12..width).step_by(24) {
                        let pixel = visible(x, y);
                        if [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                            .iter()
                            .any(|&(u, v)| visible(u, v) != pixel)
                        {
                            continue;
                        }
                        let u = 2. * (x as f32 + 0.5) / width as f32 - 1.;
                        let v = 1. - 2. * (y as f32 + 0.5) / 480.;
                        let hit = s.pick(m, u, v).map(|i| s.objects[i].name.as_str());
                        assert_eq!(hit, pixel, "pixel ({x},{y}) at width {width}");
                        hits += usize::from(hit.is_some());
                    }
                }
                assert!(hits > 0);
            }
        }
    }
}
