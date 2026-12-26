//! Tabs and split panes.
//!
//! A tab is a tree. A leaf is a pane, and a branch splits its space in two.
//! Splitting a pane swaps its leaf for a branch with the old and the new pane.

use eframe::egui::{Pos2, Rect, pos2};
use serde::{Deserialize, Serialize};

pub type PaneId = u64;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Split {
    /// Side by side.
    Right,
    /// One above the other.
    Down,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Left,
    Right,
    Up,
    Down,
}

/// `T` is a pane's number while running, and what to reopen when saved to a file.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Node<T> {
    Leaf(T),
    Branch { split: Split, share: f32, first: Box<Node<T>>, second: Box<Node<T>> },
}

/// A gap between panes that can be dragged. `path` leads to its branch: `false`
/// for the first half, `true` for the second.
pub struct Divider {
    pub rect: Rect,
    pub path: Vec<bool>,
    pub split: Split,
    /// The space that the branch divides.
    pub space: Rect,
}

const LEAST: f32 = 0.1;

fn cut(space: Rect, split: Split, share: f32, gap: f32) -> (Rect, Rect, Rect) {
    let (mut a, mut middle, mut b) = (space, space, space);
    match split {
        Split::Right => {
            let x = space.left() + (space.width() - gap) * share;
            (a.max.x, middle.min.x, middle.max.x, b.min.x) = (x, x, x + gap, x + gap);
        }
        Split::Down => {
            let y = space.top() + (space.height() - gap) * share;
            (a.max.y, middle.min.y, middle.max.y, b.min.y) = (y, y, y + gap, y + gap);
        }
    }
    (a, middle, b)
}

impl<T: Clone + PartialEq> Node<T> {
    pub fn leaves(&self) -> Vec<T> {
        match self {
            Node::Leaf(leaf) => vec![leaf.clone()],
            Node::Branch { first, second, .. } => [first.leaves(), second.leaves()].concat(),
        }
    }

    pub fn map<U>(&self, make: &mut impl FnMut(&T) -> U) -> Node<U> {
        match self {
            Node::Leaf(leaf) => Node::Leaf(make(leaf)),
            Node::Branch { split, share, first, second } => Node::Branch {
                split: *split,
                share: *share,
                first: Box::new(first.map(make)),
                second: Box::new(second.map(make)),
            },
        }
    }

    pub fn split(&mut self, at: &T, split: Split, new: T) {
        match self {
            Node::Leaf(leaf) if leaf == at => {
                let old = Box::new(Node::Leaf(leaf.clone()));
                *self = Node::Branch { split, share: 0.5, first: old, second: Box::new(Node::Leaf(new)) };
            }
            Node::Leaf(_) => {}
            Node::Branch { first, second, .. } => {
                first.split(at, split, new.clone());
                second.split(at, split, new);
            }
        }
    }

    /// The tree without one leaf. Its neighbour takes over the space.
    pub fn without(self, gone: &T) -> Option<Self> {
        match self {
            Node::Leaf(leaf) => (leaf != *gone).then_some(Node::Leaf(leaf)),
            Node::Branch { split, share, first, second } => match (first.without(gone), second.without(gone)) {
                (Some(a), Some(b)) => Some(Node::Branch { split, share, first: Box::new(a), second: Box::new(b) }),
                (one, other) => one.or(other),
            },
        }
    }

    pub fn swap(&mut self, a: &T, b: &T) {
        match self {
            Node::Leaf(leaf) if leaf == a => *leaf = b.clone(),
            Node::Leaf(leaf) if leaf == b => *leaf = a.clone(),
            Node::Leaf(_) => {}
            Node::Branch { first, second, .. } => {
                first.swap(a, b);
                second.swap(a, b);
            }
        }
    }

    /// Where each pane goes, and the gaps between them.
    pub fn layout(&self, space: Rect, gap: f32) -> (Vec<(T, Rect)>, Vec<Divider>) {
        let (mut panes, mut dividers) = (Vec::new(), Vec::new());
        self.place(space, gap, &mut Vec::new(), &mut panes, &mut dividers);
        (panes, dividers)
    }

    fn place(&self, space: Rect, gap: f32, path: &mut Vec<bool>, panes: &mut Vec<(T, Rect)>, dividers: &mut Vec<Divider>) {
        match self {
            Node::Leaf(leaf) => panes.push((leaf.clone(), space)),
            Node::Branch { split, share, first, second } => {
                let (a, middle, b) = cut(space, *split, *share, gap);
                dividers.push(Divider { rect: middle, path: path.clone(), split: *split, space });
                for (side, node, space) in [(false, first, a), (true, second, b)] {
                    path.push(side);
                    node.place(space, gap, path, panes, dividers);
                    path.pop();
                }
            }
        }
    }

    pub fn set_share(&mut self, path: &[bool], value: f32) {
        if let Node::Branch { share, first, second, .. } = self {
            match path.split_first() {
                None => *share = value.clamp(LEAST, 1.0 - LEAST),
                Some((false, rest)) => first.set_share(rest, value),
                Some((true, rest)) => second.set_share(rest, value),
            }
        }
    }

    /// Moves the nearest edge around a pane. Returns whether there was one.
    pub fn nudge(&mut self, at: &T, way: Way, step: f32) -> bool {
        let Node::Branch { split, share, first, second } = self else { return false };
        let inside = if first.leaves().contains(at) { first } else { second };
        if inside.nudge(at, way, step) {
            return true;
        }
        let change = match (*split, way) {
            (Split::Right, Way::Right) | (Split::Down, Way::Down) => step,
            (Split::Right, Way::Left) | (Split::Down, Way::Up) => -step,
            _ => return false,
        };
        *share = (*share + change).clamp(LEAST, 1.0 - LEAST);
        true
    }
}

/// The pane next to `from` in one direction: the closest one that lines up best.
pub fn neighbour<T: Copy + PartialEq>(panes: &[(T, Rect)], from: T, way: Way) -> Option<T> {
    let here = panes.iter().find(|(id, _)| *id == from)?.1;
    let c = here.center();
    let distance = |r: &Rect| -> Option<f32> {
        let near = |p: Pos2| pos2(p.x.clamp(r.left(), r.right()), p.y.clamp(r.top(), r.bottom()));
        let (ahead, aside) = match way {
            Way::Left => (here.left() - r.right(), (near(c).y - c.y).abs()),
            Way::Right => (r.left() - here.right(), (near(c).y - c.y).abs()),
            Way::Up => (here.top() - r.bottom(), (near(c).x - c.x).abs()),
            Way::Down => (r.top() - here.bottom(), (near(c).x - c.x).abs()),
        };
        (ahead >= -1.0).then_some(ahead + aside * 3.0)
    };
    panes
        .iter()
        .filter(|(id, _)| *id != from)
        .filter_map(|(id, rect)| Some((*id, distance(rect)?)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

pub struct Tab {
    pub root: Node<PaneId>,
    pub focus: PaneId,
    /// Shows only the focused pane.
    pub zoomed: bool,
    /// A name that you gave it.
    pub name: Option<String>,
    /// One of the terminal's colours, to mark it.
    pub color: Option<u8>,
    /// Something ended here while you were in another tab: whether it worked.
    pub unseen: Option<bool>,
}

impl Tab {
    pub fn new(pane: PaneId) -> Self {
        Self { root: Node::Leaf(pane), focus: pane, zoomed: false, name: None, color: None, unseen: None }
    }

    pub fn layout(&self, space: Rect, gap: f32) -> (Vec<(PaneId, Rect)>, Vec<Divider>) {
        if self.zoomed { (vec![(self.focus, space)], Vec::new()) } else { self.root.layout(space, gap) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn space() -> Rect {
        Rect::from_min_max(pos2(0.0, 0.0), pos2(210.0, 110.0))
    }

    /// 1 on the left, 2 above 3 on the right.
    fn three() -> Node<PaneId> {
        let mut root = Node::Leaf(1);
        root.split(&1, Split::Right, 2);
        root.split(&2, Split::Down, 3);
        root
    }

    #[test]
    fn splits_share_the_space() {
        let (panes, dividers) = three().layout(space(), 10.0);
        assert_eq!(panes.iter().map(|p| p.0).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(panes[0].1.width(), 100.0);
        assert_eq!(panes[2].1, Rect::from_min_max(pos2(110.0, 60.0), pos2(210.0, 110.0)));
        assert_eq!(dividers.len(), 2);
    }

    #[test]
    fn closing_gives_the_space_back() {
        let root = three().without(&2).unwrap();
        assert_eq!(root.leaves(), [1, 3]);
        let root = root.without(&1).unwrap();
        assert_eq!(root, Node::Leaf(3));
        assert_eq!(root.without(&3), None);
    }

    #[test]
    fn neighbours() {
        let (panes, _) = three().layout(space(), 10.0);
        assert_eq!(neighbour(&panes, 1, Way::Right), Some(2));
        assert_eq!(neighbour(&panes, 3, Way::Left), Some(1));
        assert_eq!(neighbour(&panes, 2, Way::Down), Some(3));
        assert_eq!(neighbour(&panes, 1, Way::Up), None);
    }

    #[test]
    fn nudging_moves_the_right_edge() {
        let mut root = three();
        assert!(root.nudge(&3, Way::Up, 0.1));
        let (panes, _) = root.layout(space(), 10.0);
        assert!((panes[1].1.height() - 40.0).abs() < 0.01);
        assert_eq!(panes[0].1.width(), 100.0);
        assert!(!Node::Leaf(1).nudge(&1, Way::Up, 0.1));
    }
}
