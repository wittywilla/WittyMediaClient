//! A screen of the headset's own (the keyboard, the menu, the bar): a scene two hands can point at, and its picture.

use glam::Vec2;
use wgpu::{CommandEncoder, Device, Queue};
use witty_paint::{Gpu, Marks, Pictures, Text, Views};
use witty_scene::{Action, Direction, NodeId, Scene};

use crate::sheet::{PAINT, Sheet, Sheets};
use crate::space::{Shape, Which};

/// What everything of ours is drawn with.
pub struct Kit<'a> {
    pub device: &'a Device,
    pub queue: &'a Queue,
    pub encoder: &'a mut CommandEncoder,
    pub sheets: &'a mut dyn Sheets,
}

pub struct Board {
    which: Which,
    scene: Option<Scene>,
    /// Pixels to a point.
    scale: f32,
    painter: Option<(Gpu, (u32, u32))>,
    sheet: Option<Sheet>,
    /// What each hand is on.
    on: [Option<NodeId>; 2],
    pressed: Option<NodeId>,
    /// What a game controller or the arrow keys are on.
    pub focused: Option<NodeId>,
    dirty: bool,
}

impl Board {
    pub fn new(which: Which, scale: f32) -> Self {
        Self {
            which,
            scene: None,
            scale,
            painter: None,
            sheet: None,
            on: [None; 2],
            pressed: None,
            focused: None,
            dirty: false,
        }
    }

    pub fn show(&mut self, scene: Scene) {
        if self.scene.as_ref() == Some(&scene) {
            return;
        }
        if self.focused.is_some_and(|id| scene.node(id).is_none()) {
            self.focused = None;
        }
        self.scene = Some(scene);
        self.dirty = true;
    }

    /// Lets go of its picture too: it is made again when it's next shown.
    pub fn hide(&mut self) {
        *self = Self::new(self.which, self.scale);
    }

    pub fn is_shown(&self) -> bool {
        self.scene.is_some()
    }

    pub fn size(&self) -> (f32, f32) {
        self.scene.as_ref().map_or((1.0, 1.0), |scene| scene.size)
    }

    pub fn sheet(&self) -> Option<&Sheet> {
        self.sheet.as_ref().filter(|sheet| sheet.drawn && self.scene.is_some())
    }

    /// The point of the scene at a place of the surface.
    pub fn point(&self, uv: Vec2) -> (f32, f32) {
        let (w, h) = self.size();
        (uv.x * w, uv.y * h)
    }

    /// What a hand is on now. Returns whether it came to something to press.
    pub fn hover(&mut self, hand: usize, uv: Option<Vec2>) -> bool {
        let at = uv.map(|uv| self.point(uv));
        let over = at.zip(self.scene.as_ref()).and_then(|((x, y), scene)| scene.hit(x, y)).map(|node| node.id);
        let new = over != self.on[hand];
        if new {
            self.on[hand] = over;
            self.dirty = true;
        }
        new && over.is_some()
    }

    /// What a hand is on, and what that does.
    pub fn over(&self, hand: usize) -> Option<(NodeId, Action)> {
        let id = self.on[hand]?;
        Some((id, self.action(id)?))
    }

    /// A press of what a hand is on: what it does.
    pub fn press(&mut self, hand: usize) -> Option<Action> {
        let id = self.on[hand]?;
        self.pressed = Some(id);
        self.dirty = true;
        self.action(id)
    }

    pub fn release(&mut self) {
        self.dirty |= self.pressed.take().is_some();
    }

    pub fn action(&self, id: NodeId) -> Option<Action> {
        self.scene.as_ref()?.node(id)?.action.clone()
    }

    /// One step with the arrows. Returns what has focus then.
    pub fn step(&mut self, way: Direction) -> Option<NodeId> {
        let scene = self.scene.as_ref()?;
        let next = match self.focused {
            Some(from) => witty_scene::step(scene, Some(from), way).unwrap_or(from),
            None => scene.default_focus.or_else(|| witty_scene::step(scene, None, way))?,
        };
        self.dirty |= self.focused != Some(next);
        self.focused = Some(next);
        self.focused
    }

    pub fn draw(&mut self, kit: &mut Kit<'_>, text: &mut Text, shape: &Shape) -> Result<(), String> {
        let Some(scene) = &self.scene else { return Ok(()) };
        let size = ((scene.size.0 * self.scale).ceil() as u32, (scene.size.1 * self.scale).ceil() as u32);
        if self.sheet.as_ref().is_none_or(|sheet| sheet.size != size) {
            self.sheet = None;
            self.sheet = Some(kit.sheets.make(kit.device, self.which, size, shape)?);
            self.dirty = true;
        }
        let Some(sheet) = self.sheet.as_mut().filter(|_| self.dirty) else { return Ok(()) };
        if self.painter.as_ref().is_none_or(|(_, made)| *made != size) {
            self.painter = Some((Gpu::new(kit.device, kit.queue, PAINT, size.0, size.1), size));
        }
        let Some((painter, _)) = &mut self.painter else { return Ok(()) };
        let target = sheet.begin()?;
        // Both hands' marks can't be told to the painter, so the one that came last to something shows.
        let marks = Marks { focused: self.focused, hovered: self.on[0].or(self.on[1]), pressed: self.pressed };
        let (device, queue) = (kit.device, kit.queue);
        let mut none = Pictures::default();
        self.dirty = painter.render(
            scene,
            self.scale,
            marks,
            text,
            &mut none,
            device,
            queue,
            kit.encoder,
            &target,
            None,
            &Views::default(),
            1.0,
        )?;
        sheet.drawn = true;
        Ok(())
    }

    /// Lets go of what only drawing it again needs, for a picture that hardly ever changes.
    pub fn settle(&mut self) {
        if !self.dirty {
            self.painter = None;
        }
    }

    /// The encoder was handed in.
    pub fn sent(&mut self) {
        if let Some(sheet) = &mut self.sheet {
            sheet.sent();
        }
    }
}
