//! Moving focus with a remote, a game controller or arrow keys, by the SDUI rules: left and right stay in a row, up and
//! down go to the previous or next row in reading order and land where focus last was in it.

use std::collections::HashMap;

use crate::{Node, NodeId, Scene};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
    /// Tab and a screen reader's next: reading order, through everything.
    Next,
    Previous,
}

/// Which member of each row last had focus.
#[derive(Clone, Debug, Default)]
pub struct FocusMemory {
    rows: HashMap<String, NodeId>,
}

fn row_of(node: &Node) -> Option<&str> {
    node.focus.as_ref()?.group.as_deref()
}

impl FocusMemory {
    /// The member of the row `id` is in that last had focus.
    pub fn recall(&self, scene: &Scene, id: NodeId) -> Option<NodeId> {
        let remembered = *self.rows.get(row_of(scene.node(id)?)?)?;
        (row_of(scene.node(remembered)?) == row_of(scene.node(id)?)).then_some(remembered)
    }

    pub fn remember(&mut self, scene: &Scene, id: NodeId) {
        if let Some(row) = scene.node(id).and_then(row_of) {
            self.rows.insert(row.to_owned(), id);
        }
    }

    /// Where focus goes from `from`, or `None` when it stays put.
    pub fn step(&self, scene: &Scene, from: Option<NodeId>, direction: Direction) -> Option<NodeId> {
        let mut stops: Vec<(u32, &Node)> =
            scene.nodes.iter().filter_map(|node| Some((node.focus.as_ref()?.order, node))).collect();
        stops.sort_by_key(|(order, _)| *order);
        let stops: Vec<&Node> = stops.into_iter().map(|(_, node)| node).collect();
        let Some(at) = from.and_then(|id| stops.iter().position(|node| node.id == id)) else {
            return scene.default_focus.or_else(|| stops.first().map(|node| node.id));
        };

        let here = row_of(stops[at]);
        let together = |node: &Node| here.is_some() && row_of(node) == here;
        let next = match direction {
            Direction::Next => stops.get(at + 1).copied(),
            Direction::Previous => at.checked_sub(1).map(|index| stops[index]),
            Direction::Right => stops.get(at + 1).copied().filter(|node| together(node)),
            Direction::Left => at.checked_sub(1).map(|index| stops[index]).filter(|node| together(node)),
            Direction::Down => stops[at..].iter().copied().find(|node| node.id != stops[at].id && !together(node)),
            Direction::Up => stops[..at].iter().rev().copied().find(|node| !together(node)),
        }?;
        if !matches!(direction, Direction::Up | Direction::Down) {
            return Some(next.id);
        }
        let Some(row) = row_of(next) else { return Some(next.id) };
        let members = || stops.iter().filter(|node| row_of(node) == Some(row));
        let remembered = self.rows.get(row).filter(|id| members().any(|node| node.id == **id));
        remembered.copied().or_else(|| members().next().map(|node| node.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Focus, Paint, Rect, Theme};

    fn scene() -> Scene {
        let mut scene = Scene::new("Test", (100.0, 100.0), &Theme::default());
        let stops = [("hero", None), ("a1", Some("a")), ("a2", Some("a")), ("b1", Some("b")), ("b2", Some("b"))];
        for (index, (key, group)) in stops.into_iter().enumerate() {
            scene.push(key, Rect::default(), None, Paint::None).focus =
                Some(Focus { order: index as u32 + 1, group: group.map(str::to_owned) });
        }
        scene
    }

    #[test]
    fn rows_keep_left_and_right_and_remember_where_focus_was() {
        let scene = scene();
        let id = NodeId::of;
        let mut memory = FocusMemory::default();
        let go = |memory: &FocusMemory, from: &str, direction| memory.step(&scene, Some(id(from)), direction);

        assert_eq!(memory.step(&scene, None, Direction::Down), Some(id("hero")));
        assert_eq!(go(&memory, "hero", Direction::Right), None);
        assert_eq!(go(&memory, "hero", Direction::Down), Some(id("a1")));
        assert_eq!(go(&memory, "a1", Direction::Right), Some(id("a2")));
        assert_eq!(go(&memory, "a2", Direction::Right), None);
        assert_eq!(go(&memory, "a2", Direction::Down), Some(id("b1")));
        assert_eq!(go(&memory, "b2", Direction::Up), Some(id("a1")));
        memory.remember(&scene, id("a2"));
        assert_eq!(go(&memory, "b2", Direction::Up), Some(id("a2")));
        assert_eq!(go(&memory, "b2", Direction::Down), None);
        assert_eq!(go(&memory, "a2", Direction::Next), Some(id("b1")));
    }
}
