// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What is done with the lines before they are joined, `close-paths`, and after it: `remove-duplicated-segments` and `fix-move-to`.

use std::cmp::Ordering;
use std::rc::Rc;

use crate::geom::number::close;
use crate::path::{Command, Segment};
use crate::value::Point;

/// `close-paths`: each close is the line that it draws.
pub fn without_closes(content: &[Segment]) -> Vec<Segment> {
    let mut all = Vec::new();
    let mut start = Point::new(0.0, 0.0);
    let mut at: Option<Point> = None;
    for segment in content {
        if segment.command != Command::Close {
            all.push(*segment);
            at = Some(segment.to);
        } else if at.take().is_some_and(|at| at.distance(start) >= 0.01) {
            all.push(Segment::line(start));
        }
        if segment.command == Command::Move {
            start = segment.to;
        }
    }
    all
}

/// `fix-move-to`: a line that does not start where the one before it ended needs a move.
pub fn with_moves(content: &[Segment]) -> Vec<Segment> {
    let mut all = Vec::new();
    let mut at: Option<Point> = None;
    for segment in content {
        if at != Some(segment.from) {
            all.push(Segment::start(segment.from));
        }
        all.push(*segment);
        at = Some(segment.to);
    }
    all
}

/// `remove-duplicated-segments`: of the lines with the same ends, in any of the two ways, only the first one stays.
pub fn without_repeated(content: Vec<Segment>) -> Vec<Segment> {
    let mut seen = Seen(None);
    let mut kept = content;
    kept.retain(|Segment { from, to, .. }| {
        let (forth, back) = ([from.x, from.y, to.x, to.y], [to.x, to.y, from.x, from.y]);
        let is_new = !seen.has(&forth) && !seen.has(&back);
        seen.add(forth);
        is_new
    });
    kept
}

type Ends = [f64; 4];

/// Almost the same is the same, so the order is not a real one and what is found depends on the shape of the tree.
/// That is why this is the red-black tree of ClojureScript and not any other set.
struct Seen(Link);

type Link = Option<Rc<Node>>;

#[derive(Clone)]
struct Node {
    red: bool,
    ends: Ends,
    left: Link,
    right: Link,
}

fn compare(a: &Ends, b: &Ends) -> Ordering {
    if a.iter().zip(b).all(|(a, b)| close(*a, *b)) {
        return Ordering::Equal;
    }
    let orders = a.iter().zip(b).map(|(a, b)| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    orders.fold(Ordering::Equal, Ordering::then)
}

fn node(red: bool, ends: Ends, left: Link, right: Link) -> Node {
    Node { red, ends, left, right }
}

fn is_red(link: &Link) -> bool {
    link.as_ref().is_some_and(|node| node.red)
}

fn black(link: &Link) -> Link {
    link.as_ref().map(|node| {
        Rc::new(Node {
            red: false,
            ..(**node).clone()
        })
    })
}

impl Seen {
    fn has(&self, ends: &Ends) -> bool {
        let mut at = &self.0;
        while let Some(node) = at {
            at = match compare(ends, &node.ends) {
                Ordering::Equal => return true,
                Ordering::Less => &node.left,
                Ordering::Greater => &node.right,
            };
        }
        false
    }

    fn add(&mut self, ends: Ends) {
        if let Some(root) = added(&self.0, ends) {
            self.0 = Some(Rc::new(Node { red: false, ..root }));
        }
    }
}

/// `tree-map-add`. Nothing when it was there.
fn added(tree: &Link, ends: Ends) -> Option<Node> {
    let Some(tree) = tree else {
        return Some(node(true, ends, None, None));
    };
    let parent = (**tree).clone();
    match compare(&ends, &tree.ends) {
        Ordering::Equal => None,
        Ordering::Less => added(&tree.left, ends).map(|inserted| with_left(parent, inserted)),
        Ordering::Greater => added(&tree.right, ends).map(|inserted| with_right(parent, inserted)),
    }
}

/// `add-left` and `balance-left`.
fn with_left(parent: Node, inserted: Node) -> Node {
    if !parent.red && inserted.red {
        if is_red(&inserted.left) {
            let right = node(false, parent.ends, inserted.right, parent.right);
            return node(true, inserted.ends, black(&inserted.left), Some(Rc::new(right)));
        }
        if let Some(middle) = inserted.right.as_ref().filter(|middle| middle.red) {
            let left = node(false, inserted.ends, inserted.left.clone(), middle.left.clone());
            let right = node(false, parent.ends, middle.right.clone(), parent.right);
            return node(true, middle.ends, Some(Rc::new(left)), Some(Rc::new(right)));
        }
    }
    Node {
        left: Some(Rc::new(inserted)),
        ..parent
    }
}

/// `add-right` and `balance-right`.
fn with_right(parent: Node, inserted: Node) -> Node {
    if !parent.red && inserted.red {
        if is_red(&inserted.right) {
            let left = node(false, parent.ends, parent.left, inserted.left);
            return node(true, inserted.ends, Some(Rc::new(left)), black(&inserted.right));
        }
        if let Some(middle) = inserted.left.as_ref().filter(|middle| middle.red) {
            let left = node(false, parent.ends, parent.left, middle.left.clone());
            let right = node(false, inserted.ends, middle.right.clone(), inserted.right.clone());
            return node(true, middle.ends, Some(Rc::new(left)), Some(Rc::new(right)));
        }
    }
    Node {
        right: Some(Rc::new(inserted)),
        ..parent
    }
}
