//! Evaluate trusted local launch scripts in the editor and save a portable
//! curve. Drop Lab projects store sampled values only.
use super::*;
use mlua::{ChunkMode, HookTriggers, Lua, StdLib};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    time::Instant,
};
const FILE: &str = "launch.local.lua";
const INTERVALS: usize = 256;
pub fn validate(curve: &[f32]) -> Result<(), String> {
    if !curve.is_empty()
        && (curve.len() != INTERVALS + 1 || curve.iter().any(|v| !(-12.0..=12.).contains(v)))
    {
        return Err("Invalid launch curve".into());
    }
    Ok(())
}
pub fn sample(curve: &[f32], x: f32) -> Option<f32> {
    if curve.len() != INTERVALS + 1 || !x.is_finite() {
        return None;
    }
    let p = x.clamp(0., WIDTH) / WIDTH * INTERVALS as f32;
    let i = (p as usize).min(INTERVALS - 1);
    Some(curve[i] + (curve[i + 1] - curve[i]) * (p - i as f32))
}
fn bake(text: &str) -> mlua::Result<Vec<f32>> {
    let lua = Lua::new_with(StdLib::MATH, Default::default())?;
    lua.set_memory_limit(2 * 1024 * 1024)?;
    lua.set_hook(
        HookTriggers::new().every_nth_instruction(150_000),
        |_, _| {
            Err(mlua::Error::runtime(
                "Launch script exceeded the instruction limit",
            ))
        },
    );
    let env = lua.create_table()?;
    env.set("math", lua.globals().get::<mlua::Table>("math")?)?;
    let launch: mlua::Function = lua
        .load(text)
        .set_mode(ChunkMode::Text)
        .set_environment(env)
        .eval()?;
    let mut samples = Vec::with_capacity(INTERVALS + 1);
    for i in 0..=INTERVALS {
        let v = launch.call::<f32>(WIDTH * i as f32 / INTERVALS as f32)?;
        if !v.is_finite() {
            return Err(mlua::Error::runtime("Non-finite launch speed"));
        }
        samples.push(v.clamp(-12., 12.));
    }
    Ok(samples)
}
#[derive(Default)]
pub struct Watch {
    enabled: bool,
    next: Option<Instant>,
    last: Option<String>,
    message: String,
}
impl Watch {
    fn reload(&mut self, text: String, curve: &mut Vec<f32>) {
        if self.last.as_ref() == Some(&text) {
            return;
        }
        match bake(&text) {
            Ok(values) => {
                *curve = values;
                self.message = "Launch curve updated".into();
            }
            Err(e) => self.message = format!("Kept previous curve. {e}"),
        }
        self.last = Some(text);
    }
    fn read() -> Result<String, String> {
        let mut text = String::new();
        let f = fs::File::open(FILE).map_err(|e| e.to_string())?;
        f.take(65537)
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
        if text.len() > 65536 {
            return Err("Script exceeds 64 KiB".into());
        }
        Ok(text)
    }
    pub fn poll(&mut self, ctx: &egui::Context, curve: &mut Vec<f32>) {
        if !self.enabled {
            return;
        }
        let now = Instant::now();
        if self.next.is_none_or(|t| t <= now) {
            self.next = Some(now + Duration::from_millis(500));
            match Self::read() {
                Ok(text) => self.reload(text, curve),
                Err(e) => {
                    self.last = None;
                    self.message = e;
                }
            }
        }
        ctx.request_repaint_after(self.next.unwrap().saturating_duration_since(now));
    }
    pub fn panel(&mut self, ui: &mut egui::Ui, curve: &mut Vec<f32>) {
        ui.collapsing("Launch script", |ui| {
            ui.small("Edit launch.local.lua in the working folder. Watch only trusted scripts.");
            if !Path::new(FILE).exists() && ui.button("Create local script").clicked() {
                self.message = match fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(FILE)
                    .and_then(|mut f| f.write_all(SCRIPT.as_bytes()))
                {
                    Ok(_) => "Created launch.local.lua".into(),
                    Err(e) => e.to_string(),
                };
            }
            if ui.checkbox(&mut self.enabled, "Watch local file").changed() {
                self.next = None;
                self.last = None;
                ui.ctx().request_repaint();
            }
            if !curve.is_empty() {
                ui.label("Custom curve active");
                if ui.button("Use built-in script").clicked() {
                    curve.clear();
                    *self = Self::default();
                }
            }
            ui.label(&self.message);
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoints_and_interpolation() {
        let curve = bake("return function(x) return x-8 end").unwrap();
        for x in [0., 4.123, 16.] {
            assert_eq!(sample(&curve, x), Some(x - 8.));
        }
        assert!(validate(&[0.]).is_err());
    }
    #[test]
    fn launch_script_has_math_only() {
        assert!(bake("return function(x) return #('ab'):rep(3) end").is_err());
    }
    #[test]
    fn failure_preserves_last_curve() {
        let mut watch = Watch::default();
        let mut curve = vec![];
        watch.reload(SCRIPT.into(), &mut curve);
        let previous = curve.clone();
        assert_eq!(curve.len(), 257);
        for bad in [
            "return )",
            "return function() return 0/0 end",
            "while true do end",
            "return os.time()",
        ] {
            watch.reload(bad.into(), &mut curve);
            assert_eq!(curve, previous);
            assert!(watch.message.starts_with("Kept"));
        }
    }
}
