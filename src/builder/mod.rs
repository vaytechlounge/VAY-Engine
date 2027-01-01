//! A level document and a separate play session. Editing never advances physics.
use super::*;
use serde::{Deserialize, Serialize};
mod sequence;
mod ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Kind {
    Player,
    Block,
    Pickup,
    Hazard,
    Exit,
    Art,
}
use Kind::*;
impl Kind {
    fn color(self) -> [u8; 3] {
        match self {
            Player => [64, 240, 195],
            Block => [64, 91, 120],
            Pickup => [255, 187, 75],
            Hazard => [251, 87, 118],
            Exit => [137, 150, 255],
            Art => [182, 220, 235],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    name: String,
    kind: Kind,
    parent: Option<usize>,
    local: [f32; 2],
    size: [f32; 2],
    color: [u8; 3],
    sprite: String,
    layer: u8,
    mask: u8,
}
impl Node {
    fn new(kind: Kind, pos: Vec2) -> Self {
        Self {
            name: format!("{kind:?}"),
            kind,
            parent: None,
            local: pos.to_array(),
            size: match kind {
                Player => [0.65, 0.9],
                Block => [3., 0.65],
                Pickup => [0.46, 0.46],
                Exit => [0.8, 1.8],
                Hazard => [0.8, 0.6],
                Art => [0.7, 0.7],
            },
            color: kind.color(),
            sprite: String::new(),
            layer: match kind {
                Player => 0,
                Block => 1,
                Hazard => 2,
                _ => 3,
            },
            mask: 15,
        }
    }
    fn half(&self) -> Vec2 {
        Vec2::from(self.size) * 0.5
    }
    fn interacts(&self, other: &Self) -> bool {
        self.mask & (1 << other.layer) != 0 && other.mask & (1 << self.layer) != 0
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Label {
    text: String,
    anchor: [f32; 2],
    size: f32,
    color: [u8; 3],
}
impl Default for Label {
    fn default() -> Self {
        Self {
            text: "{score} / {total}".into(),
            anchor: [0.04, 0.06],
            size: 0.34,
            color: [255, 203, 132],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Level {
    pub(crate) title: String,
    width: f32,
    gravity: f32,
    speed: f32,
    jump: f32,
    follow: bool,
    layers: [String; 4],
    pub nodes: Vec<Node>,
    hud: Vec<Label>,
}
impl Default for Level {
    fn default() -> Self {
        Self {
            title: "Untitled".into(),
            width: 16.,
            gravity: 0.,
            speed: 5.,
            jump: 10.,
            follow: true,
            layers: [
                "Player".into(),
                "Solid".into(),
                "Danger".into(),
                "Items".into(),
            ],
            nodes: vec![],
            hud: vec![],
        }
    }
}
impl Level {
    pub fn has_exit(&self) -> bool {
        self.nodes.iter().any(|n| n.kind == Exit)
    }
    pub fn copper() -> Self {
        let mut l = Self {
            title: "Copper Crossing".into(),
            width: 32.,
            gravity: 26.,
            speed: 6.,
            jump: 10.5,
            ..Self::default()
        };
        l.nodes.push(Node::new(Player, Vec2::new(1.5, 6.9)));
        let mut lamp = Node::new(Art, Vec2::new(0.14, -0.12));
        lamp.parent = Some(0);
        lamp.name = "Visor".into();
        lamp.size = [0.28, 0.18];
        lamp.color = [13, 44, 60];
        l.nodes.push(lamp);
        let mut floor = Node::new(Block, Vec2::new(16., 8.25));
        floor.size = [32., 1.5];
        floor.name = "Viaduct".into();
        l.nodes.push(floor);
        for x in [5., 11., 17., 23., 28.] {
            let mut spike = Node::new(Hazard, Vec2::new(x, 7.2));
            spike.name = format!("Arc {x}");
            l.nodes.push(spike);
            l.nodes.push(Node::new(Pickup, Vec2::new(x, 5.55)));
        }
        l.nodes.push(Node::new(Exit, Vec2::new(31., 6.6)));
        l.hud = vec![
            Label {
                text: "COPPER CROSSING     /     {score} of {total}".into(),
                ..Default::default()
            },
            Label {
                text: "{time} s".into(),
                anchor: [0.85, 0.06],
                color: [119, 230, 214],
                ..Default::default()
            },
        ];
        l
    }
    fn chain(&self, i: usize) -> Result<Vec<usize>, String> {
        let mut stack = Vec::new();
        let mut cur = Some(i);
        while let Some(id) = cur {
            if stack.contains(&id) {
                return Err("Parent cycle".into());
            }
            stack.push(id);
            cur = self.nodes.get(id).ok_or("Broken parent link")?.parent;
        }
        Ok(stack)
    }
    fn world(&self, i: usize) -> Vec2 {
        let mut pos = Vec2::ZERO;
        let mut cur = Some(i);
        while let Some(id) = cur {
            let n = &self.nodes[id];
            pos += Vec2::from(n.local);
            cur = n.parent;
        }
        pos
    }
    fn set_world(&mut self, i: usize, pos: Vec2) {
        let base = self.nodes[i]
            .parent
            .map(|id| self.world(id))
            .unwrap_or_default();
        self.nodes[i].local = (pos - base).to_array();
    }
    fn parent(&mut self, i: usize, new: Option<usize>) -> Result<(), String> {
        if let Some(id) = new {
            if self.chain(id)?.contains(&i) {
                return Err("Cannot parent an object to its descendant".into());
            }
        }
        let p = self.world(i);
        self.nodes[i].parent = new;
        self.set_world(i, p);
        Ok(())
    }
    fn delete(&mut self, i: usize) {
        for j in 0..self.nodes.len() {
            if self.nodes[j].parent == Some(i) {
                self.parent(j, None).unwrap();
            }
        }
        self.nodes.remove(i);
        for n in &mut self.nodes {
            if let Some(id) = &mut n.parent {
                if *id > i {
                    *id -= 1;
                }
            }
        }
    }
    pub fn textures(&self) -> Vec<&String> {
        self.nodes
            .iter()
            .map(|n| &n.sprite)
            .filter(|s| !s.is_empty())
            .collect()
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.nodes.len() > 256
            || self.hud.len() > 16
            || self.title.len() > 256
            || !(16.0..=128.).contains(&self.width)
            || !(0.0..=50.).contains(&self.gravity)
            || !(1.0..=10.).contains(&self.speed)
            || !(1.0..=16.).contains(&self.jump)
            || self.layers.iter().any(|s| s.len() > 96)
        {
            return Err("Invalid level settings".into());
        }
        if self.nodes.iter().filter(|n| n.kind == Player).count() > 1 {
            return Err("Only one player is allowed".into());
        }
        for (i, n) in self.nodes.iter().enumerate() {
            self.chain(i)?;
            let p = self.world(i);
            if n.name.len() > 160
                || n.layer >= 4
                || n.mask > 15
                || !n.size.iter().all(|s| (0.1..=128.).contains(s))
                || !(0.0..=self.width).contains(&p.x)
                || !(0.0..=HEIGHT).contains(&p.y)
            {
                return Err(format!("Check object {} and its children", i + 1));
            }
            if n.kind == Player
                && (n.parent.is_some() || n.size[0] > self.width || n.size[1] > HEIGHT)
            {
                return Err("Player must be a root and fit inside the level".into());
            }
            if !n.sprite.is_empty()
                && (!n.sprite.to_ascii_lowercase().ends_with(".png")
                    || n.sprite.contains(['/', '\\', ':'])
                    || n.sprite.chars().any(char::is_control)
                    || n.sprite.len() > 255)
            {
                return Err("Invalid sprite name".into());
            }
        }
        for h in &self.hud {
            if h.text.len() > 512
                || !(0.15..=1.).contains(&h.size)
                || !h.anchor.iter().all(|v| (0.0..=1.).contains(v))
            {
                return Err("Invalid HUD".into());
            }
        }
        Ok(())
    }
    pub fn playable(&self) -> Result<(), String> {
        self.validate()?;
        let i = self
            .nodes
            .iter()
            .position(|n| n.kind == Player)
            .ok_or("Add a player to play or export")?;
        let p = &self.nodes[i];
        let pos = self.world(i);
        if pos.cmplt(p.half()).any() || pos.cmpgt(Vec2::new(self.width, HEIGHT) - p.half()).any() {
            return Err("Move the player fully inside the level".into());
        }
        for (j, n) in self.nodes.iter().enumerate() {
            if n.kind == Block && p.interacts(n) && overlap(pos, self.world(j), p.half() + n.half())
            {
                return Err("Player starts inside a block".into());
            }
        }
        Ok(())
    }
}
fn overlap(a: Vec2, b: Vec2, half: Vec2) -> bool {
    (a - b).abs().cmplt(half - 0.00001).all()
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Outcome {
    Running,
    Won,
    Lost,
}
struct Run {
    player: usize,
    pos: Vec2,
    vy: f32,
    grounded: bool,
    taken: Vec<bool>,
    time: f32,
    status: Outcome,
    acc: f32,
    jump: bool,
    origins: Vec<Vec2>,
    attached: Vec<bool>,
}
impl Run {
    fn new(l: &Level) -> Result<Self, String> {
        l.playable()?;
        let player = l.nodes.iter().position(|n| n.kind == Player).unwrap();
        let ids = 0..l.nodes.len();
        Ok(Self {
            player,
            pos: l.world(player),
            vy: 0.,
            grounded: false,
            taken: vec![false; l.nodes.len()],
            time: 0.,
            status: Outcome::Running,
            acc: 0.,
            jump: false,
            origins: ids.clone().map(|i| l.world(i)).collect(),
            attached: ids.map(|i| l.chain(i).unwrap().contains(&player)).collect(),
        })
    }
    fn position(&self, i: usize) -> Vec2 {
        self.origins[i]
            + if self.attached[i] {
                self.pos - self.origins[self.player]
            } else {
                Vec2::ZERO
            }
    }
    fn score(&self) -> usize {
        self.taken.iter().filter(|v| **v).count()
    }
    #[cfg(test)]
    fn advance(&mut self, l: &Level, input: Vec2, jump: bool, dt: f32) {
        self.update(l, input, jump, dt, &mut Default::default());
    }
    fn update(&mut self, l: &Level, input: Vec2, jump: bool, dt: f32, rules: &mut rules::Rules) {
        let total = l.nodes.iter().filter(|n| n.kind == Pickup).count();
        self.acc += dt.clamp(0., 0.1);
        self.jump |= jump;
        while self.acc >= DT && self.status == Outcome::Running {
            self.acc -= DT;
            if self.time == 0. {
                rules.event("start", 0., 0., self.pos, total);
            }
            self.time += DT;
            let instructions = rules.event("update", self.time, DT, self.pos, total - self.score());
            let pace = instructions.movement.unwrap_or(l.speed);
            let p = &l.nodes[self.player];
            let mut speed = input.normalize_or_zero() * pace;
            if l.gravity > 0. {
                if self.jump && self.grounded {
                    self.vy = -instructions.jump.unwrap_or(l.jump)
                }
                self.vy = (self.vy + l.gravity * DT).min(18.);
                speed = Vec2::new(input.x * pace, self.vy);
            }
            self.jump = false;
            self.grounded = false;
            for axis in 0..2 {
                let delta = speed[axis] * DT;
                if delta == 0. {
                    continue;
                }
                self.pos[axis] += delta;
                for (i, n) in l.nodes.iter().enumerate() {
                    if n.kind != Block || self.attached[i] || !p.interacts(n) {
                        continue;
                    }
                    let extent = p.half() + n.half();
                    if overlap(self.pos, self.origins[i], extent) {
                        self.pos[axis] = self.origins[i][axis] - extent[axis] * delta.signum();
                        if axis == 1 {
                            self.grounded = delta > 0.;
                            self.vy = 0.;
                        }
                    }
                }
            }
            self.pos.x = self.pos.x.clamp(p.half().x, l.width - p.half().x);
            if self.pos.y < p.half().y {
                self.pos.y = p.half().y;
                self.vy = 0.;
            }
            if l.gravity == 0. {
                self.pos.y = self.pos.y.min(HEIGHT - p.half().y);
            }
            if self.pos.y > HEIGHT + p.half().y {
                rules.event("loss", self.time, DT, self.pos, total - self.score());
                self.status = Outcome::Lost;
                return;
            }
            let mut exit = false;
            for (i, n) in l.nodes.iter().enumerate() {
                if self.taken[i]
                    || !p.interacts(n)
                    || !overlap(self.pos, self.position(i), p.half() + n.half())
                {
                    continue;
                }
                match n.kind {
                    Hazard => {
                        rules.event("loss", self.time, DT, self.pos, total - self.score());
                        self.status = Outcome::Lost;
                        return;
                    }
                    Pickup => {
                        self.taken[i] = true;
                        rules.event("collect", self.time, DT, self.pos, total - self.score());
                    }
                    Exit => exit = true,
                    _ => {}
                }
            }
            let all = l
                .nodes
                .iter()
                .enumerate()
                .all(|(i, n)| n.kind != Pickup || self.taken[i]);
            if exit && all {
                rules.event("win", self.time, DT, self.pos, 0);
                self.status = Outcome::Won
            }
        }
    }
}
pub struct Builder {
    pub level: Level,
    others: Vec<Level>,
    index: usize,
    delay: f32,
    remove_pending: bool,
    rules: rules::Rules,
    selected: Option<usize>,
    pub textures: browser::Browser,
    run: Option<Run>,
    camera: f32,
    undo: Vec<Level>,
    redo: Vec<Level>,
    notice: String,
    drag: Option<(Level, Vec2)>,
    paused: bool,
}
impl Builder {
    pub fn new(level: Level, player: bool) -> Self {
        let run = if player { Run::new(&level).ok() } else { None };
        Self {
            level,
            others: vec![],
            index: 0,
            delay: 0.,
            remove_pending: false,
            rules: Default::default(),
            selected: None,
            textures: Default::default(),
            run,
            camera: 8.,
            undo: vec![],
            redo: vec![],
            notice: String::new(),
            drag: None,
            paused: false,
        }
    }
    fn remember(&mut self, l: Level) {
        if self.undo.len() >= 64 {
            self.undo.remove(0);
        }
        self.undo.push(l);
        self.redo.clear();
    }
    fn undo(&mut self) {
        if let Some(old) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.level, old));
            self.selected = None;
            self.notice.clear();
            self.drag = None;
        }
    }
    fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.level, next));
            self.selected = None;
            self.notice.clear();
            self.drag = None;
        }
    }
    fn commit(&mut self, next: Level) -> bool {
        if let Err(e) = next.validate() {
            self.notice = e;
            return false;
        }
        if next == self.level {
            return false;
        }
        let old = std::mem::replace(&mut self.level, next);
        self.remember(old);
        self.notice.clear();
        true
    }
    fn center(&self) -> f32 {
        let x = match &self.run {
            Some(r) if self.level.follow => r.pos.x,
            Some(_) => 8.,
            None => self.camera,
        };
        x.clamp(8., self.level.width - 8.)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn basic() -> Level {
        let mut l = Level::default();
        for (kind, x) in [(Player, 1.), (Pickup, 3.), (Exit, 5.)] {
            l.nodes.push(Node::new(kind, Vec2::new(x, 4.)));
        }
        l
    }
    #[test]
    fn blank_saves_before_playable() {
        let mut b = Builder::new(Level::default(), false);
        assert!(b.level.validate().is_ok());
        assert!(Run::new(&b.level).is_err());
        b.place(Node::new(Player, Vec2::ZERO)).unwrap();
        assert!(b.place(Node::new(Player, Vec2::ZERO)).is_err());
        assert!(b.level.playable().is_ok());
    }
    #[test]
    fn redo_reapplies_and_new_edit_clears_it() {
        let mut b = Builder::new(basic(), false);
        let mut moved = b.level.clone();
        moved.nodes[1].local = [4., 4.];
        assert!(b.commit(moved.clone()));
        b.undo();
        assert_eq!(b.level, basic());
        b.redo();
        assert_eq!(b.level, moved);
        b.undo();
        let mut other = b.level.clone();
        other.title = "Other".into();
        assert!(b.commit(other));
        assert!(b.redo.is_empty());
        b.redo();
        assert_eq!(b.level.title, "Other");
    }
    #[test]
    fn parenting_keeps_world_position() {
        let mut l = basic();
        let initial = l.world(2);
        l.parent(2, Some(1)).unwrap();
        assert_eq!(l.world(2), initial);
        l.parent(1, Some(0)).unwrap();
        assert!(l.parent(0, Some(2)).is_err());
        l.set_world(0, Vec2::new(2., 4.));
        assert_eq!(l.world(2), initial + Vec2::X);
        l.delete(1);
        assert_eq!(l.world(1), initial + Vec2::X);
        assert_eq!(l.nodes[1].parent, None);
    }
    #[test]
    fn bad_links_and_paths_rejected() {
        let mut l = basic();
        l.nodes[1].parent = Some(999);
        assert!(l.validate().is_err());
        l.nodes[1].parent = Some(1);
        assert!(l.validate().is_err());
        l.nodes[1].parent = None;
        l.nodes[1].sprite = "../private.png".into();
        assert!(l.validate().is_err());
    }
    #[test]
    fn top_down_collect_then_exit() {
        let l = basic();
        let mut r = Run::new(&l).unwrap();
        for _ in 0..120 {
            r.advance(&l, Vec2::X, false, DT);
        }
        assert_eq!(r.status, Outcome::Won);
        assert_eq!(r.score(), 1);
        assert_eq!(l.world(0), Vec2::new(1., 4.));
    }
    #[test]
    fn masks_are_mutual() {
        let mut l = basic();
        l.nodes[1].kind = Hazard;
        l.nodes[1].layer = 2;
        for off in [None, Some(0usize), Some(1usize)] {
            let mut test = l.clone();
            if let Some(i) = off {
                let other = test.nodes[1 - i].layer;
                test.nodes[i].mask &= !(1 << other);
            }
            let mut r = Run::new(&test).unwrap();
            for _ in 0..120 {
                r.advance(&test, Vec2::X, false, DT);
            }
            assert_eq!(
                r.status,
                if off.is_none() {
                    Outcome::Lost
                } else {
                    Outcome::Won
                }
            );
        }
    }
    #[test]
    fn zero_mask_disables_pickups_and_exit() {
        let mut l = basic();
        l.nodes[0].mask = 0;
        let mut r = Run::new(&l).unwrap();
        for _ in 0..120 {
            r.advance(&l, Vec2::X, false, DT);
        }
        assert_eq!(r.status, Outcome::Running);
        assert_eq!(r.score(), 0);
    }
    #[test]
    fn wall_collision() {
        let mut l = basic();
        l.nodes[1].kind = Block;
        let mut r = Run::new(&l).unwrap();
        for _ in 0..120 {
            r.advance(&l, Vec2::X, false, DT);
        }
        assert!(r.pos.x < 2.6);
        assert_eq!(r.status, Outcome::Running);
    }
    #[test]
    fn copper_crossing_reachable() {
        let l = Level::copper();
        let mut r = Run::new(&l).unwrap();
        let mut jumps = 0;
        let marks = [2.6, 8.6, 14.6, 20.6, 25.6];
        for _ in 0..720 {
            let jump = jumps < marks.len() && r.pos.x >= marks[jumps] && r.grounded;
            if jump {
                jumps += 1;
            }
            r.advance(&l, Vec2::X, jump, DT);
            assert_ne!(r.status, Outcome::Lost, "lost at {:?}, jump {jumps}", r.pos);
            assert!(r.position(1).distance(r.pos + Vec2::new(0.14, -0.12)) < 0.0001);
        }
        assert_eq!(r.score(), 5);
        assert_eq!(r.status, Outcome::Won);
        let mut b = Builder::new(l, false);
        b.run = Some(r);
        assert_eq!(b.center(), 24.);
        b.level.follow = false;
        assert_eq!(b.center(), 8.);
    }
    #[test]
    fn builder_and_player_draw() {
        for player in [false, true] {
            let ctx = egui::Context::default();
            let mut b = Builder::new(Level::copper(), player);
            for selection in [None, Some(1)] {
                b.selected = selection;
                let frame = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            Size::new(1160., 620.),
                        )),
                        ..Default::default()
                    },
                    |ctx| b.show(ctx, player, false),
                );
                assert!(!ctx
                    .tessellate(frame.shapes, frame.pixels_per_point)
                    .is_empty());
            }
        }
    }
}
