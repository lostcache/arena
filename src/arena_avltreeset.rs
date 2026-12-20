use std::cell::Cell;

use crate::{
    arena::*,
    arena_vec::{ArenaVecErr, Avec},
};

#[derive(Debug)]
pub struct Node<T> {
    val: T,
    left: Option<usize>,
    right: Option<usize>,
    height: i32,
    parent: Option<usize>,
    visited_for_iter: Cell<bool>,
}

impl<T> Node<T>
where
    T: PartialOrd + PartialEq + Clone,
{
    fn new(val: T, height: i32, parent: Option<usize>) -> Self {
        Self {
            val,
            left: None,
            right: None,
            height,
            parent,
            visited_for_iter: Cell::new(false),
        }
    }
}

struct AAvlTreeSet<'a, T> {
    root: Option<usize>,
    buf: Avec<'a, Node<T>>,
    len: usize,
}

impl<'a, T> AAvlTreeSet<'a, T>
where
    T: PartialOrd + PartialEq + Clone,
{
    fn with_capacity(arena: &'a Arena, cap: usize) -> Result<Self, ArenaErr> {
        Ok(Self {
            root: None,
            buf: Avec::with_capacity(arena, cap)?,
            len: 0,
        })
    }

    pub fn len(&self) -> usize {
        self.len
    }

    fn insert_at(
        &mut self,
        curr_node_idx: Option<usize>,
        ele: T,
        parent: Option<usize>,
    ) -> Result<Option<usize>, ArenaVecErr> {
        match curr_node_idx {
            None => {
                self.buf.push(Node::new(ele, 0, parent))?;
                Ok(Some(self.buf.len() - 1))
            }

            Some(node_idx) => {
                let left = self.buf[node_idx].left;
                let right = self.buf[node_idx].right;
                if ele < self.buf[node_idx].val {
                    self.buf[node_idx].left = self.insert_at(left, ele, Some(node_idx))?;
                } else {
                    self.buf[node_idx].right = self.insert_at(right, ele, Some(node_idx))?;
                }
                Self::update_height(self.buf.as_mut_slice(), node_idx);
                Ok(self.rebalance(Some(node_idx)))
            }
        }
    }

    fn update_height(buf: &mut [Node<T>], node_idx: usize) {
        let (mut lh, mut rh) = (-1, -1);
        if let Some(left) = buf[node_idx].left {
            lh = buf[left].height;
        }
        if let Some(right) = buf[node_idx].right {
            rh = buf[right].height;
        }
        buf[node_idx].height = 1 + lh.max(rh);
    }

    fn height_diff(&self, node_idx: Option<usize>) -> i32 {
        if node_idx.is_none() || node_idx.unwrap() >= self.len {
            return 0;
        }

        let node_idx = node_idx.unwrap();
        let (mut lh, mut rh) = (-1, -1);
        if let Some(left) = self.buf[node_idx].left {
            lh = self.buf[left].height;
        }
        if let Some(right) = self.buf[node_idx].right {
            rh = self.buf[right].height;
        }
        lh - rh
    }

    fn rotate_right(&mut self, node_idx: Option<usize>) -> Option<usize> {
        let node_idx = node_idx?;
        let node_left_child_idx = self.buf[node_idx].left?;
        let node_parent = self.buf[node_idx].parent;

        // update curr root's and its left child's parents
        self.buf[node_idx].parent = Some(node_left_child_idx);
        self.buf[node_left_child_idx].parent = node_parent;

        // perform the rotation
        let node_left_child_right_child_idx = self.buf[node_left_child_idx].right;
        self.buf[node_left_child_idx].right = Some(node_idx);
        self.buf[node_idx].left = node_left_child_right_child_idx;

        Self::update_height(self.buf.as_mut_slice(), node_idx);
        Self::update_height(self.buf.as_mut_slice(), node_left_child_idx);

        // update the root's left child's right child's parent if exists
        if let Some(node_left_child_right_child_idx) = node_left_child_right_child_idx {
            self.buf[node_left_child_right_child_idx].parent = Some(node_idx);
        }

        // new root
        Some(node_left_child_idx)
    }

    fn rotate_left(&mut self, node_idx: Option<usize>) -> Option<usize> {
        let node_idx = node_idx?;
        let node_right_child_idx = self.buf[node_idx].right?;
        let node_parent = self.buf[node_idx].parent;

        // update curr root's and its right child's parents
        self.buf[node_idx].parent = Some(node_right_child_idx);
        self.buf[node_right_child_idx].parent = node_parent;

        // perform the rotation;
        let node_right_child_left_child_idx = self.buf[node_right_child_idx].left;
        self.buf[node_right_child_idx].left = Some(node_idx);
        self.buf[node_idx].right = node_right_child_left_child_idx;

        Self::update_height(self.buf.as_mut_slice(), node_idx);
        Self::update_height(self.buf.as_mut_slice(), node_right_child_idx);

        // update root's right child's left child's parent if exists
        if let Some(node_right_child_left_child_idx) = node_right_child_left_child_idx {
            self.buf[node_right_child_left_child_idx].parent = Some(node_idx);
        }

        // new root
        Some(node_right_child_idx)
    }

    fn rebalance(&mut self, node_idx: Option<usize>) -> Option<usize> {
        node_idx?;
        let node_idx = node_idx.unwrap();
        Self::update_height(self.buf.as_mut_slice(), node_idx);

        let height_diff = self.height_diff(Some(node_idx));

        if height_diff > 1 {
            if self.height_diff(self.buf[node_idx].left) < 0 {
                self.buf[node_idx].left = self.rotate_left(self.buf[node_idx].left);
            }
            return self.rotate_right(Some(node_idx));
        }

        if height_diff < -1 {
            if self.height_diff(self.buf[node_idx].right) > 0 {
                self.buf[node_idx].right = self.rotate_right(self.buf[node_idx].right);
            }
            return self.rotate_left(Some(node_idx));
        }

        Some(node_idx)
    }

    fn check_contains(&self, curr_node: Option<usize>, ele: &T) -> bool {
        match curr_node {
            None => false,
            Some(node_idx) => {
                if &self.buf[node_idx].val == ele {
                    return true;
                }

                if ele < &self.buf[node_idx].val {
                    self.check_contains(self.buf[node_idx].left, ele)
                } else {
                    self.check_contains(self.buf[node_idx].right, ele)
                }
            }
        }
    }

    pub fn contains(&self, ele: &T) -> bool {
        if self.len == 0 {
            return false;
        }

        self.check_contains(self.root, ele)
    }

    pub fn insert(&mut self, ele: T) -> Result<(), ArenaErr> {
        if self.contains(&ele) {
            return Ok(());
        }

        let idx = self
            .insert_at(self.root, ele, None)
            .map_err(|_| ArenaErr::Realloc)?;
        self.root = idx;
        self.len += 1;

        Ok(())
    }

    fn swap_node_values(&mut self, idx1: usize, idx2: usize) {
        if idx1 == idx2 {
            return;
        }
        let buf = self.buf.as_mut_slice();
        if idx1 < idx2 {
            let (left_mut_slice, right_mut_slice) = buf.split_at_mut(idx2);
            std::mem::swap(&mut left_mut_slice[idx1].val, &mut right_mut_slice[0].val);
        } else {
            let (left_mut_slice, right_mut_slice) = buf.split_at_mut(idx1);
            std::mem::swap(&mut left_mut_slice[idx2].val, &mut right_mut_slice[0].val);
        }
    }

    fn handle_remove(
        &mut self,
        node_idx: Option<usize>,
        ele: &T,
        parent: Option<usize>,
    ) -> Option<usize> {
        let idx = node_idx?;
        if ele < &self.buf[idx].val {
            self.buf[idx].left = self.handle_remove(self.buf[idx].left, ele, Some(idx));
        } else if ele > &self.buf[idx].val {
            self.buf[idx].right = self.handle_remove(self.buf[idx].right, ele, Some(idx));
        } else {
            match (self.buf[idx].left, self.buf[idx].right) {
                (None, None) => return None,
                (Some(left), None) => {
                    self.buf[left].parent = parent;
                    return Some(left);
                }
                (None, Some(right)) => {
                    self.buf[right].parent = parent;
                    return Some(right);
                }
                (Some(_), Some(right)) => {
                    let mut successor_idx = right;
                    while self.buf[successor_idx].left.is_some() {
                        successor_idx = self.buf[successor_idx].left.unwrap();
                    }
                    self.swap_node_values(idx, successor_idx);
                    self.buf[idx].right = self.handle_remove(Some(right), ele, Some(idx));
                }
            }
        }

        self.rebalance(Some(idx))
    }

    pub fn remove(&mut self, ele: &T) {
        if !self.contains(ele) {
            return;
        }

        self.root = self.handle_remove(self.root, ele, None);
        self.len -= 1;
    }
}

pub struct AAvlTreeSetIter<'a, T> {
    curr_node_idx: Option<usize>,
    nodes: &'a [Node<T>],
    root: Option<usize>,
}

impl<'a, T> AAvlTreeSet<'a, T> {
    pub fn iter(&mut self) -> AAvlTreeSetIter<'_, T> {
        AAvlTreeSetIter {
            curr_node_idx: None,
            nodes: self.buf.as_slice(),
            root: self.root,
        }
    }
}

impl<'b, T> Iterator for AAvlTreeSetIter<'b, T> {
    type Item = &'b Node<T>;

    fn next(&mut self) -> Option<Self::Item> {
        self.root?;
        match self.curr_node_idx {
            None => {
                let mut curr_node_idx = self.root.unwrap();
                while self.nodes[curr_node_idx].left.is_some() {
                    curr_node_idx = self.nodes[curr_node_idx].left.unwrap();
                }
                self.nodes[curr_node_idx].visited_for_iter.set(true);
                self.curr_node_idx = Some(curr_node_idx);
                Some(&self.nodes[curr_node_idx])
            }
            Some(curr_node_idx) => {
                let right = self.nodes[curr_node_idx].right;
                if let Some(right_idx) = right {
                    let mut curr_node_idx = right_idx;
                    while self.nodes[curr_node_idx].left.is_some() {
                        curr_node_idx = self.nodes[curr_node_idx].left.unwrap();
                    }
                    self.nodes[curr_node_idx].visited_for_iter.set(true);
                    self.curr_node_idx = Some(curr_node_idx);
                    Some(&self.nodes[curr_node_idx])
                } else {
                    let mut temp_curr_node_idx = curr_node_idx;
                    while self.nodes[temp_curr_node_idx].parent.is_some()
                        && self.nodes[temp_curr_node_idx].visited_for_iter.get()
                    {
                        temp_curr_node_idx = self.nodes[temp_curr_node_idx].parent.unwrap();
                    }

                    if !self.nodes[temp_curr_node_idx].visited_for_iter.get() {
                        self.nodes[temp_curr_node_idx].visited_for_iter.set(true);
                        self.curr_node_idx = Some(temp_curr_node_idx);
                        return Some(&self.nodes[temp_curr_node_idx]);
                    }

                    for n in self.nodes.iter() {
                        n.visited_for_iter.set(false);
                    }
                    None
                }
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    // Tree diagrams below show each node as value(index), where index is the buffer position.

    #[test]
    fn with_capacity() {
        let a = Arena::new(1024);
        let ahs: Result<AAvlTreeSet<i32>, ArenaErr> = AAvlTreeSet::with_capacity(&a, 1024);
        assert!(!ahs.is_ok());
        let ahs: Result<AAvlTreeSet<i32>, ArenaErr> = AAvlTreeSet::with_capacity(&a, 2);
        assert!(ahs.is_ok());
    }

    #[test]
    fn contains() {
        let a = Arena::new(1024);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 16).unwrap();
        assert!(!ahs.contains(&1));
        ahs.insert(1).unwrap();
        assert!(ahs.contains(&1));
        assert_eq!(ahs.buf[0].parent, None);
    }

    #[test]
    ///        5(0)
    ///       / \
    ///    3(1) 7(2)
    ///    / \    \
    /// 2(3) 4(4) 8(5)
    fn update_height() {
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(5, 0, None)).is_ok());
        assert!(ahs.buf.push(Node::new(3, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(2, 0, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(4, 0, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(8, 0, Some(2))).is_ok());
        ahs.len = 6;
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[1].left = Some(3);
        ahs.buf[1].right = Some(4);
        ahs.buf[2].right = Some(5);
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[1].parent, Some(0));
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[3].parent, Some(1));
        assert_eq!(ahs.buf[4].parent, Some(1));
        assert_eq!(ahs.buf[5].parent, Some(2));

        AAvlTreeSet::update_height(ahs.buf.as_mut_slice(), 3);
        assert_eq!(ahs.buf[3].height, 0);
        AAvlTreeSet::update_height(ahs.buf.as_mut_slice(), 4);
        assert_eq!(ahs.buf[4].height, 0);
        AAvlTreeSet::update_height(ahs.buf.as_mut_slice(), 1);
        assert_eq!(ahs.buf[1].height, 1);
        AAvlTreeSet::update_height(ahs.buf.as_mut_slice(), 5);
        assert_eq!(ahs.buf[5].height, 0);
        AAvlTreeSet::update_height(ahs.buf.as_mut_slice(), 2);
        assert_eq!(ahs.buf[2].height, 1);
        AAvlTreeSet::update_height(ahs.buf.as_mut_slice(), 0);
        assert_eq!(ahs.buf[0].height, 2);
    }

    #[test]
    ///      5 (0)                  3 (1)
    ///     / \                    / \
    ///    3(1) 7(2)    →        2(3) 5(0)
    ///   / \                          / \
    ///  2(3) 4(4)                   4(4) 7(2)
    fn rotate_right() {
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(5, 2, None)).is_ok());
        assert!(ahs.buf.push(Node::new(3, 1, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(2, 0, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(4, 0, Some(1))).is_ok());
        ahs.len = 5;
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[1].left = Some(3);
        ahs.buf[1].right = Some(4);

        assert_eq!(ahs.rotate_right(Some(0)), Some(1));
        assert_eq!(ahs.buf[1].left, Some(3));
        assert_eq!(ahs.buf[1].right, Some(0));
        assert_eq!(ahs.buf[0].left, Some(4));
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].height, 1);
        assert_eq!(ahs.buf[1].height, 2);
        assert_eq!(ahs.buf[2].height, 0);
        assert_eq!(ahs.buf[3].height, 0);
        assert_eq!(ahs.buf[4].height, 0);
        assert_eq!(ahs.buf[0].parent, Some(1));
        assert_eq!(ahs.buf[1].parent, None);
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[3].parent, Some(1));
        assert_eq!(ahs.buf[4].parent, Some(0));

        // Cannot rotate a node without a left child, and its parent must not change.
        assert_eq!(ahs.rotate_right(Some(4)), None);
        assert_eq!(ahs.buf[4].parent, Some(0));
        assert_eq!(ahs.buf[0].parent, Some(1));
    }

    #[test]
    ///    4 (0)                   6 (2)
    ///   / \                     / \
    ///  2(1) 6(2)     →         4(0) 7(4)
    ///      / \                / \
    ///     5(3) 7(4)          2(1) 5(3)
    fn rotate_left() {
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(4, 2, None)).is_ok());
        assert!(ahs.buf.push(Node::new(2, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(6, 1, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(5, 0, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 0, Some(2))).is_ok());
        ahs.len = 5;
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[2].left = Some(3);
        ahs.buf[2].right = Some(4);

        assert_eq!(ahs.rotate_left(Some(0)), Some(2));
        assert_eq!(ahs.buf[2].left, Some(0));
        assert_eq!(ahs.buf[2].right, Some(4));
        assert_eq!(ahs.buf[0].left, Some(1));
        assert_eq!(ahs.buf[0].right, Some(3));
        assert_eq!(ahs.buf[0].height, 1);
        assert_eq!(ahs.buf[2].height, 2);
        assert_eq!(ahs.buf[1].height, 0);
        assert_eq!(ahs.buf[3].height, 0);
        assert_eq!(ahs.buf[4].height, 0);
        assert_eq!(ahs.buf[0].parent, Some(2));
        assert_eq!(ahs.buf[1].parent, Some(0));
        assert_eq!(ahs.buf[2].parent, None);
        assert_eq!(ahs.buf[3].parent, Some(0));
        assert_eq!(ahs.buf[4].parent, Some(2));

        // Cannot rotate a node without a right child, and its parent must not change.
        assert_eq!(ahs.rotate_left(Some(4)), None);
        assert_eq!(ahs.buf[4].parent, Some(2));
        assert_eq!(ahs.buf[2].parent, None);
    }

    #[test]
    fn height_diff() {
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert_eq!(ahs.height_diff(Some(0)), 0);

        assert!(ahs.buf.push(Node::new(3, 1, None)).is_ok());
        assert!(ahs.buf.push(Node::new(2, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(4, 0, Some(0))).is_ok());
        ahs.len = 3;
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        assert_eq!(ahs.height_diff(Some(0)), 0);

        assert!(ahs.buf.push(Node::new(5, 1, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(6, 0, Some(3))).is_ok());
        ahs.len = 5;
        ahs.buf[2].right = Some(3);
        ahs.buf[3].right = Some(4);
        ahs.buf[2].height = 2;
        ahs.buf[0].height = 3;
        assert_eq!(ahs.height_diff(Some(0)), -2);
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[1].parent, Some(0));
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[3].parent, Some(2));
        assert_eq!(ahs.buf[4].parent, Some(3));
    }

    #[test]
    fn rebalance() {
        // Balanced: no rotation.
        //   3(0)             3(0)
        //  / \       →       / \
        // 2(1) 4(2)        2(1) 4(2)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(3, 1, None)).is_ok());
        assert!(ahs.buf.push(Node::new(2, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(4, 0, Some(0))).is_ok());
        ahs.len = 3;
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);

        assert_eq!(ahs.rebalance(Some(0)), Some(0));
        assert_eq!(ahs.buf[0].left, Some(1));
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].height, 1);
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[1].parent, Some(0));
        assert_eq!(ahs.buf[2].parent, Some(0));

        // Left-left imbalance: single right rotation.
        //     5(0)                    3(1)
        //    /                        / \
        // 3(1)            →         2(2) 5(0)
        // / \                            /
        //2(2) 4(3)                      4(3)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(5, 2, None)).is_ok());
        assert!(ahs.buf.push(Node::new(3, 1, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(2, 0, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(4, 0, Some(1))).is_ok());
        ahs.len = 4;
        ahs.buf[0].left = Some(1);
        ahs.buf[1].left = Some(2);
        ahs.buf[1].right = Some(3);

        assert_eq!(ahs.rebalance(Some(0)), Some(1));
        assert_eq!(ahs.buf[1].left, Some(2));
        assert_eq!(ahs.buf[1].right, Some(0));
        assert_eq!(ahs.buf[0].left, Some(3));
        assert_eq!(ahs.buf[0].right, None);
        assert_eq!(ahs.buf[0].height, 1);
        assert_eq!(ahs.buf[1].height, 2);
        assert_eq!(ahs.buf[0].parent, Some(1));
        assert_eq!(ahs.buf[1].parent, None);
        assert_eq!(ahs.buf[2].parent, Some(1));
        assert_eq!(ahs.buf[3].parent, Some(0));

        // Right-right imbalance: single left rotation.
        // 4(0)                    6(1)
        //  \                      / \
        //   6(1)        →        4(0) 7(3)
        //  / \                    \
        //5(2) 7(3)                5(2)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(4, 2, None)).is_ok());
        assert!(ahs.buf.push(Node::new(6, 1, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(5, 0, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 0, Some(1))).is_ok());
        ahs.len = 4;
        ahs.buf[0].right = Some(1);
        ahs.buf[1].left = Some(2);
        ahs.buf[1].right = Some(3);

        assert_eq!(ahs.rebalance(Some(0)), Some(1));
        assert_eq!(ahs.buf[1].left, Some(0));
        assert_eq!(ahs.buf[1].right, Some(3));
        assert_eq!(ahs.buf[0].left, None);
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].height, 1);
        assert_eq!(ahs.buf[1].height, 2);
        assert_eq!(ahs.buf[0].parent, Some(1));
        assert_eq!(ahs.buf[1].parent, None);
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[3].parent, Some(1));

        // Left-right imbalance: rotate left on left child, then rotate right on node.
        //     5(0)                         3(3)
        //    / \                          /   \
        // 2(1) 8(2)           →         2(1)  5(0)
        //    \                                 /   \
        //     3(3)                           4(4) 8(2)
        //      \
        //       4(4)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(5, 3, None)).is_ok());
        assert!(ahs.buf.push(Node::new(2, 2, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(8, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(3, 1, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(4, 0, Some(3))).is_ok());
        ahs.len = 5;
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[1].right = Some(3);
        ahs.buf[3].right = Some(4);

        assert_eq!(ahs.rebalance(Some(0)), Some(3));
        assert_eq!(ahs.buf[3].left, Some(1));
        assert_eq!(ahs.buf[3].right, Some(0));
        assert_eq!(ahs.buf[0].left, Some(4));
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].height, 1);
        assert_eq!(ahs.buf[1].height, 0);
        assert_eq!(ahs.buf[2].height, 0);
        assert_eq!(ahs.buf[3].height, 2);
        assert_eq!(ahs.buf[4].height, 0);
        assert_eq!(ahs.buf[0].parent, Some(3));
        assert_eq!(ahs.buf[1].parent, Some(3));
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[3].parent, None);
        assert_eq!(ahs.buf[4].parent, Some(0));

        // Right-left imbalance: rotate right on right child, then rotate left on node.
        //     10(0)                       15(3)
        //    /  \                        /    \
        // 5(1) 20(2)          →       10(0)  20(2)
        //       /                     /   \
        //    15(3)                  5(1)  12(4)
        //     /
        //  12(4)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(10, 3, None)).is_ok());
        assert!(ahs.buf.push(Node::new(5, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(20, 2, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(15, 1, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(12, 0, Some(3))).is_ok());
        ahs.len = 5;
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[2].left = Some(3);
        ahs.buf[3].left = Some(4);

        assert_eq!(ahs.rebalance(Some(0)), Some(3));
        assert_eq!(ahs.buf[3].left, Some(0));
        assert_eq!(ahs.buf[3].right, Some(2));
        assert_eq!(ahs.buf[0].left, Some(1));
        assert_eq!(ahs.buf[0].right, Some(4));
        assert_eq!(ahs.buf[0].height, 1);
        assert_eq!(ahs.buf[1].height, 0);
        assert_eq!(ahs.buf[2].height, 0);
        assert_eq!(ahs.buf[3].height, 2);
        assert_eq!(ahs.buf[4].height, 0);
        assert_eq!(ahs.buf[0].parent, Some(3));
        assert_eq!(ahs.buf[1].parent, Some(0));
        assert_eq!(ahs.buf[2].parent, Some(3));
        assert_eq!(ahs.buf[3].parent, None);
        assert_eq!(ahs.buf[4].parent, Some(0));
    }

    #[test]
    fn insert() {
        // Empty tree:
        //  None  →  5(0)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert_eq!(ahs.root, None);
        ahs.insert(5).unwrap();
        assert_eq!(ahs.len(), 1);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].val, 5);
        assert_eq!(ahs.buf[0].left, None);
        assert_eq!(ahs.buf[0].right, None);
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[0].height, 0);

        // Duplicate insert:
        // 5(0) → 5(0)
        ahs.insert(5).unwrap();
        assert_eq!(ahs.len(), 1);
        assert_eq!(ahs.buf.len(), 1);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].val, 5);

        // Insert into non-empty tree without rotation:
        //   2(0)
        //  /    \
        // 1(1)  3(2)
        //          \
        //           4(3)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        ahs.insert(2).unwrap();
        ahs.insert(1).unwrap();
        ahs.insert(3).unwrap();
        ahs.insert(4).unwrap();

        assert_eq!(ahs.len(), 4);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].val, 2);
        assert_eq!(ahs.buf[0].left, Some(1));
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[0].height, 2);
        assert_eq!(ahs.buf[1].val, 1);
        assert_eq!(ahs.buf[1].parent, Some(0));
        assert_eq!(ahs.buf[1].height, 0);
        assert_eq!(ahs.buf[2].val, 3);
        assert_eq!(ahs.buf[2].right, Some(3));
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[2].height, 1);
        assert_eq!(ahs.buf[3].val, 4);
        assert_eq!(ahs.buf[3].parent, Some(2));
        assert_eq!(ahs.buf[3].height, 0);

        // Balanced:
        //   2(0)
        //  /    \
        // 1(1)  3(2)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        ahs.insert(2).unwrap();
        ahs.insert(1).unwrap();
        ahs.insert(3).unwrap();

        assert_eq!(ahs.len(), 3);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].val, 2);
        assert_eq!(ahs.buf[0].left, Some(1));
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[0].height, 1);
        assert_eq!(ahs.buf[1].val, 1);
        assert_eq!(ahs.buf[1].parent, Some(0));
        assert_eq!(ahs.buf[1].height, 0);
        assert_eq!(ahs.buf[2].val, 3);
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[2].height, 0);

        // Left-left imbalance: single right rotation.
        //   3(0)              2(1)
        //  /          →       /    \
        // 2(1)              1(2)   3(0)
        // /
        // 1(2)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        ahs.insert(3).unwrap();
        ahs.insert(2).unwrap();
        ahs.insert(1).unwrap();

        assert_eq!(ahs.len(), 3);
        assert_eq!(ahs.root, Some(1));
        assert_eq!(ahs.buf[1].val, 2);
        assert_eq!(ahs.buf[1].left, Some(2));
        assert_eq!(ahs.buf[1].right, Some(0));
        assert_eq!(ahs.buf[1].parent, None);
        assert_eq!(ahs.buf[1].height, 1);
        assert_eq!(ahs.buf[2].val, 1);
        assert_eq!(ahs.buf[2].parent, Some(1));
        assert_eq!(ahs.buf[2].height, 0);
        assert_eq!(ahs.buf[0].val, 3);
        assert_eq!(ahs.buf[0].parent, Some(1));
        assert_eq!(ahs.buf[0].height, 0);

        // Right-right imbalance: single left rotation.
        // 1(0)                  2(1)
        //  \           →       /    \
        //   2(1)              1(0)   3(2)
        //    \
        //     3(2)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        ahs.insert(1).unwrap();
        ahs.insert(2).unwrap();
        ahs.insert(3).unwrap();

        assert_eq!(ahs.len(), 3);
        assert_eq!(ahs.root, Some(1));
        assert_eq!(ahs.buf[1].val, 2);
        assert_eq!(ahs.buf[1].left, Some(0));
        assert_eq!(ahs.buf[1].right, Some(2));
        assert_eq!(ahs.buf[1].parent, None);
        assert_eq!(ahs.buf[1].height, 1);
        assert_eq!(ahs.buf[0].val, 1);
        assert_eq!(ahs.buf[0].parent, Some(1));
        assert_eq!(ahs.buf[0].height, 0);
        assert_eq!(ahs.buf[2].val, 3);
        assert_eq!(ahs.buf[2].parent, Some(1));
        assert_eq!(ahs.buf[2].height, 0);

        // Left-right imbalance: left rotation on left child, then right rotation on root.
        //   3(0)                  2(2)
        //  /          →          /    \
        // 1(1)                  1(1)   3(0)
        //  \
        //   2(2)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        ahs.insert(3).unwrap();
        ahs.insert(1).unwrap();
        ahs.insert(2).unwrap();

        assert_eq!(ahs.len(), 3);
        assert_eq!(ahs.root, Some(2));
        assert_eq!(ahs.buf[2].val, 2);
        assert_eq!(ahs.buf[2].left, Some(1));
        assert_eq!(ahs.buf[2].right, Some(0));
        assert_eq!(ahs.buf[2].parent, None);
        assert_eq!(ahs.buf[2].height, 1);
        assert_eq!(ahs.buf[1].val, 1);
        assert_eq!(ahs.buf[1].parent, Some(2));
        assert_eq!(ahs.buf[1].height, 0);
        assert_eq!(ahs.buf[0].val, 3);
        assert_eq!(ahs.buf[0].parent, Some(2));
        assert_eq!(ahs.buf[0].height, 0);

        // Right-left imbalance: right rotation on right child, then left rotation on root.
        // 1(0)                      2(2)
        //  \           →           /    \
        //   3(1)                  1(0)   3(1)
        //  /
        // 2(2)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        ahs.insert(1).unwrap();
        ahs.insert(3).unwrap();
        ahs.insert(2).unwrap();

        assert_eq!(ahs.len(), 3);
        assert_eq!(ahs.root, Some(2));
        assert_eq!(ahs.buf[2].val, 2);
        assert_eq!(ahs.buf[2].left, Some(0));
        assert_eq!(ahs.buf[2].right, Some(1));
        assert_eq!(ahs.buf[2].parent, None);
        assert_eq!(ahs.buf[2].height, 1);
        assert_eq!(ahs.buf[0].val, 1);
        assert_eq!(ahs.buf[0].parent, Some(2));
        assert_eq!(ahs.buf[0].height, 0);
        assert_eq!(ahs.buf[1].val, 3);
        assert_eq!(ahs.buf[1].parent, Some(2));
        assert_eq!(ahs.buf[1].height, 0);

        // Deeper imbalance below root:
        // Insert 8, 4, 12, 2, 5, 10, 14, 1, 3, 9, 15, then 0.
        // Before inserting 0:
        //             8(0)
        //           /      \
        //        4(1)      12(2)
        //       /   \      /    \
        //     2(3)  5(4) 10(5) 14(6)
        //    /  \         /        \
        //  1(7) 3(8)    9(9)      15(10)
        //
        // After inserting 0, node 4(1) rotates right:
        //             8(0)
        //           /      \
        //        2(3)      12(2)
        //       /    \     /    \
        //     1(7)  4(1) 10(5) 14(6)
        //     /     /  \    /       \
        //   0(11) 3(8) 5(4) 9(9)   15(10)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        ahs.insert(8).unwrap();
        ahs.insert(4).unwrap();
        ahs.insert(12).unwrap();
        ahs.insert(2).unwrap();
        ahs.insert(5).unwrap();
        ahs.insert(10).unwrap();
        ahs.insert(14).unwrap();
        ahs.insert(1).unwrap();
        ahs.insert(3).unwrap();
        ahs.insert(9).unwrap();
        ahs.insert(15).unwrap();
        ahs.insert(0).unwrap();

        assert_eq!(ahs.len(), 12);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].val, 8);
        assert_eq!(ahs.buf[0].left, Some(3));
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[0].height, 3);

        assert_eq!(ahs.buf[3].val, 2);
        assert_eq!(ahs.buf[3].left, Some(7));
        assert_eq!(ahs.buf[3].right, Some(1));
        assert_eq!(ahs.buf[3].parent, Some(0));
        assert_eq!(ahs.buf[3].height, 2);

        assert_eq!(ahs.buf[7].val, 1);
        assert_eq!(ahs.buf[7].left, Some(11));
        assert_eq!(ahs.buf[7].parent, Some(3));
        assert_eq!(ahs.buf[7].height, 1);

        assert_eq!(ahs.buf[11].val, 0);
        assert_eq!(ahs.buf[11].parent, Some(7));
        assert_eq!(ahs.buf[11].height, 0);

        assert_eq!(ahs.buf[1].val, 4);
        assert_eq!(ahs.buf[1].left, Some(8));
        assert_eq!(ahs.buf[1].right, Some(4));
        assert_eq!(ahs.buf[1].parent, Some(3));
        assert_eq!(ahs.buf[1].height, 1);

        assert_eq!(ahs.buf[8].val, 3);
        assert_eq!(ahs.buf[8].parent, Some(1));
        assert_eq!(ahs.buf[8].height, 0);

        assert_eq!(ahs.buf[4].val, 5);
        assert_eq!(ahs.buf[4].parent, Some(1));
        assert_eq!(ahs.buf[4].height, 0);

        assert_eq!(ahs.buf[2].val, 12);
        assert_eq!(ahs.buf[2].left, Some(5));
        assert_eq!(ahs.buf[2].right, Some(6));
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[2].height, 2);

        assert_eq!(ahs.buf[5].val, 10);
        assert_eq!(ahs.buf[5].left, Some(9));
        assert_eq!(ahs.buf[5].parent, Some(2));
        assert_eq!(ahs.buf[5].height, 1);

        assert_eq!(ahs.buf[9].val, 9);
        assert_eq!(ahs.buf[9].parent, Some(5));
        assert_eq!(ahs.buf[9].height, 0);

        assert_eq!(ahs.buf[6].val, 14);
        assert_eq!(ahs.buf[6].right, Some(10));
        assert_eq!(ahs.buf[6].parent, Some(2));
        assert_eq!(ahs.buf[6].height, 1);

        assert_eq!(ahs.buf[10].val, 15);
        assert_eq!(ahs.buf[10].parent, Some(6));
        assert_eq!(ahs.buf[10].height, 0);

        // Buffer cannot grow:
        //  1(0)      insert(3) → Err(ArenaErr::Realloc)
        //    \
        //     2(1)
        let cap = 2;
        let a = Arena::new(std::mem::size_of::<Node<i32>>() * cap);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, cap).unwrap();

        ahs.insert(1).unwrap();
        ahs.insert(2).unwrap();

        assert_eq!(ahs.insert(3), Err(ArenaErr::Realloc));
        assert_eq!(ahs.len(), 2);
    }

    #[test]
    fn remove() {
        // Empty tree.
        //  None  →  None  (remove 5)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        ahs.remove(&5);
        assert_eq!(ahs.len(), 0);
        assert_eq!(ahs.root, None);
        assert!(!ahs.contains(&5));

        //     5(0)                 5(0)
        //    / \        →          / \
        //  3(1) 7(2)              3(1) 7(2)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(5, 1, None)).is_ok());
        assert!(ahs.buf.push(Node::new(3, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 0, Some(0))).is_ok());
        ahs.len = 3;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);

        // Remove a value that is not in the tree.
        ahs.remove(&9);
        assert_eq!(ahs.len(), 3);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].left, Some(1));
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].height, 1);
        assert!(ahs.contains(&3));
        assert!(ahs.contains(&5));
        assert!(ahs.contains(&7));
        assert!(!ahs.contains(&9));
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[1].parent, Some(0));
        assert_eq!(ahs.buf[2].parent, Some(0));

        // Remove all values until the tree is empty.
        ahs.remove(&3);
        assert_eq!(ahs.len(), 2);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].left, None);
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].height, 1);
        assert!(ahs.contains(&5));
        assert!(ahs.contains(&7));
        assert!(!ahs.contains(&3));
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[2].parent, Some(0));

        ahs.remove(&7);
        assert_eq!(ahs.len(), 1);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].left, None);
        assert_eq!(ahs.buf[0].right, None);
        assert_eq!(ahs.buf[0].height, 0);
        assert!(ahs.contains(&5));
        assert!(!ahs.contains(&7));
        assert_eq!(ahs.buf[0].parent, None);

        ahs.remove(&5);
        assert_eq!(ahs.len(), 0);
        assert_eq!(ahs.root, None);
        assert!(!ahs.contains(&5));

        // (None, None): remove a leaf.
        //     5(0)                 5(0)
        //    / \        →           \
        //  3(1) 7(2)                 7(2)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(5, 1, None)).is_ok());
        assert!(ahs.buf.push(Node::new(3, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 0, Some(0))).is_ok());
        ahs.len = 3;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);

        ahs.remove(&3);
        assert_eq!(ahs.len(), 2);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].left, None);
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].height, 1);
        assert!(!ahs.contains(&3));
        assert!(ahs.contains(&5));
        assert!(ahs.contains(&7));
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[2].parent, Some(0));

        // (Some, None): replace the node with its left child.
        //       5(0)                   5(0)
        //      / \          →          / \
        //    3(1) 7(2)                2(3) 7(2)
        //   /
        // 2(3)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(5, 2, None)).is_ok());
        assert!(ahs.buf.push(Node::new(3, 1, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(2, 0, Some(1))).is_ok());
        ahs.len = 4;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[1].left = Some(3);

        ahs.remove(&3);
        assert_eq!(ahs.len(), 3);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].left, Some(3));
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].height, 1);
        assert!(!ahs.contains(&3));
        assert!(ahs.contains(&2));
        assert!(ahs.contains(&5));
        assert!(ahs.contains(&7));
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[3].parent, Some(0));

        // (None, Some): replace the node with its right child.
        //       5(0)                   5(0)
        //      / \          →          / \
        //    3(1) 7(2)                4(3) 7(2)
        //      \
        //      4(3)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(5, 2, None)).is_ok());
        assert!(ahs.buf.push(Node::new(3, 1, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(4, 0, Some(1))).is_ok());
        ahs.len = 4;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[1].right = Some(3);

        ahs.remove(&3);
        assert_eq!(ahs.len(), 3);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].left, Some(3));
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].height, 1);
        assert!(!ahs.contains(&3));
        assert!(ahs.contains(&4));
        assert!(ahs.contains(&5));
        assert!(ahs.contains(&7));
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[3].parent, Some(0));

        // (Some, Some): replace the node with its in-order successor.
        //     5(0)                 7(0)
        //    / \        →          /
        //  3(1) 7(2)              3(1)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(5, 1, None)).is_ok());
        assert!(ahs.buf.push(Node::new(3, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 0, Some(0))).is_ok());
        ahs.len = 3;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);

        ahs.remove(&5);
        assert_eq!(ahs.len(), 2);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].val, 7);
        assert_eq!(ahs.buf[0].left, Some(1));
        assert_eq!(ahs.buf[0].right, None);
        assert_eq!(ahs.buf[0].height, 1);
        assert!(!ahs.contains(&5));
        assert!(ahs.contains(&3));
        assert!(ahs.contains(&7));
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[1].parent, Some(0));

        // Left-left imbalance: remove 20, then single right rotation.
        //         10(0)                            5(1)
        //        /     \                          /    \
        //      5(1)    15(2)       →            3(3)   10(0)
        //     /  \       \                      /      /   \
        //   3(3) 7(4)   20(5)                  2(6)  7(4) 15(2)
        //  /
        // 2(6)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(10, 3, None)).is_ok());
        assert!(ahs.buf.push(Node::new(5, 2, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(15, 1, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(3, 1, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 0, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(20, 0, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(2, 0, Some(3))).is_ok());
        ahs.len = 7;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[1].left = Some(3);
        ahs.buf[1].right = Some(4);
        ahs.buf[2].right = Some(5);
        ahs.buf[3].left = Some(6);

        ahs.remove(&20);
        assert_eq!(ahs.len(), 6);
        assert_eq!(ahs.root, Some(1));
        assert_eq!(ahs.buf[1].left, Some(3));
        assert_eq!(ahs.buf[1].right, Some(0));
        assert_eq!(ahs.buf[0].left, Some(4));
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].height, 1);
        assert_eq!(ahs.buf[1].height, 2);
        assert!(!ahs.contains(&20));
        assert!(ahs.contains(&2));
        assert_eq!(ahs.buf[0].parent, Some(1));
        assert_eq!(ahs.buf[1].parent, None);
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[3].parent, Some(1));
        assert_eq!(ahs.buf[4].parent, Some(0));
        assert_eq!(ahs.buf[6].parent, Some(3));

        // Right-right imbalance: remove 3, then single left rotation.
        //         10(0)                             15(2)
        //       /      \                           /     \
        //      5(1)    15(2)       →             10(0)   20(5)
        //     /         / \                      /   \       \
        //    3(3)     12(4) 20(5)               5(1) 12(4)  22(6)
        //                    \
        //                    22(6)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(10, 3, None)).is_ok());
        assert!(ahs.buf.push(Node::new(5, 1, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(15, 2, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(3, 0, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(12, 0, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(20, 1, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(22, 0, Some(5))).is_ok());
        ahs.len = 7;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[1].left = Some(3);
        ahs.buf[2].left = Some(4);
        ahs.buf[2].right = Some(5);
        ahs.buf[5].right = Some(6);

        ahs.remove(&3);
        assert_eq!(ahs.len(), 6);
        assert_eq!(ahs.root, Some(2));
        assert_eq!(ahs.buf[2].left, Some(0));
        assert_eq!(ahs.buf[2].right, Some(5));
        assert_eq!(ahs.buf[0].left, Some(1));
        assert_eq!(ahs.buf[0].right, Some(4));
        assert_eq!(ahs.buf[0].height, 1);
        assert_eq!(ahs.buf[2].height, 2);
        assert_eq!(ahs.buf[5].height, 1);
        assert!(!ahs.contains(&3));
        assert!(ahs.contains(&22));
        assert_eq!(ahs.buf[0].parent, Some(2));
        assert_eq!(ahs.buf[1].parent, Some(0));
        assert_eq!(ahs.buf[2].parent, None);
        assert_eq!(ahs.buf[4].parent, Some(0));
        assert_eq!(ahs.buf[5].parent, Some(2));
        assert_eq!(ahs.buf[6].parent, Some(5));

        // Left-right imbalance: remove 12, rotate left on left child, then rotate right on node.
        //           10(0)                                  7(4)
        //         /        \                              /    \
        //       5(1)      15(2)          →             5(1)   10(0)
        //      /   \       /                          /       /   \
        //    3(3)  7(4)  12(5)                     3(3)     8(6) 15(2)
        //            \
        //            8(6)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(10, 3, None)).is_ok());
        assert!(ahs.buf.push(Node::new(5, 2, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(15, 1, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(3, 0, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 1, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(12, 0, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(8, 0, Some(4))).is_ok());
        ahs.len = 7;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[1].left = Some(3);
        ahs.buf[1].right = Some(4);
        ahs.buf[2].left = Some(5);
        ahs.buf[4].right = Some(6);

        ahs.remove(&12);
        assert_eq!(ahs.len(), 6);
        assert_eq!(ahs.root, Some(4));
        assert_eq!(ahs.buf[4].left, Some(1));
        assert_eq!(ahs.buf[4].right, Some(0));
        assert_eq!(ahs.buf[1].left, Some(3));
        assert_eq!(ahs.buf[1].right, None);
        assert_eq!(ahs.buf[0].left, Some(6));
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[0].height, 1);
        assert_eq!(ahs.buf[1].height, 1);
        assert_eq!(ahs.buf[4].height, 2);
        assert!(!ahs.contains(&12));
        assert!(ahs.contains(&8));
        assert_eq!(ahs.buf[0].parent, Some(4));
        assert_eq!(ahs.buf[1].parent, Some(4));
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[3].parent, Some(1));
        assert_eq!(ahs.buf[4].parent, None);
        assert_eq!(ahs.buf[6].parent, Some(0));

        // Right-left imbalance: remove 2, rotate right on right child, then rotate left on node.
        //           10(0)                                   12(4)
        //         /        \                                /    \
        //       5(1)       15(2)            →            10(0)   15(2)
        //      /            /  \                         /       /   \
        //    2(3)         12(4) 18(5)                  5(1)   13(6) 18(5)
        //                   \
        //                   13(6)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(10, 3, None)).is_ok());
        assert!(ahs.buf.push(Node::new(5, 1, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(15, 2, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(2, 0, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(12, 1, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(18, 0, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(13, 0, Some(4))).is_ok());
        ahs.len = 7;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[1].left = Some(3);
        ahs.buf[2].left = Some(4);
        ahs.buf[2].right = Some(5);
        ahs.buf[4].right = Some(6);

        ahs.remove(&2);
        assert_eq!(ahs.len(), 6);
        assert_eq!(ahs.root, Some(4));
        assert_eq!(ahs.buf[4].left, Some(0));
        assert_eq!(ahs.buf[4].right, Some(2));
        assert_eq!(ahs.buf[0].left, Some(1));
        assert_eq!(ahs.buf[0].right, None);
        assert_eq!(ahs.buf[2].left, Some(6));
        assert_eq!(ahs.buf[2].right, Some(5));
        assert_eq!(ahs.buf[0].height, 1);
        assert_eq!(ahs.buf[2].height, 1);
        assert_eq!(ahs.buf[4].height, 2);
        assert!(!ahs.contains(&2));
        assert!(ahs.contains(&13));
        assert_eq!(ahs.buf[0].parent, Some(4));
        assert_eq!(ahs.buf[1].parent, Some(0));
        assert_eq!(ahs.buf[2].parent, Some(4));
        assert_eq!(ahs.buf[4].parent, None);
        assert_eq!(ahs.buf[5].parent, Some(2));
        assert_eq!(ahs.buf[6].parent, Some(2));

        // (Some(_), Some(right)) with a deep successor: remove 10.
        // The successor 12(4) is below 20(2)->15(3), and it has right child 13(5).
        // This also tests (None, Some(right)) when 12(4) is replaced by 13(5).
        //         10(0)                       12(0)
        //        /     \                     /     \
        //      5(1)    20(2)       →       5(1)    20(2)
        //     /  \     /   \              /  \     /   \
        //   3(6) 7(7) 15(3) 25(8)       3(6) 7(7) 15(3) 25(8)
        //  /          /  \                      /  \
        // 2(10)     12(4) 17(9)               13(5) 17(9)
        //             \
        //            13(5)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();

        assert!(ahs.buf.push(Node::new(10, 3, None)).is_ok());
        assert!(ahs.buf.push(Node::new(5, 2, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(20, 3, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(15, 2, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(12, 1, Some(3))).is_ok());
        assert!(ahs.buf.push(Node::new(13, 0, Some(4))).is_ok());
        assert!(ahs.buf.push(Node::new(3, 1, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 0, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(25, 0, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(17, 0, Some(3))).is_ok());
        assert!(ahs.buf.push(Node::new(2, 0, Some(6))).is_ok());
        ahs.len = 11;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[1].left = Some(6);
        ahs.buf[1].right = Some(7);
        ahs.buf[2].left = Some(3);
        ahs.buf[2].right = Some(8);
        ahs.buf[3].left = Some(4);
        ahs.buf[3].right = Some(9);
        ahs.buf[4].right = Some(5);
        ahs.buf[6].left = Some(10);

        ahs.remove(&10);
        assert_eq!(ahs.len(), 10);
        assert_eq!(ahs.root, Some(0));
        assert_eq!(ahs.buf[0].val, 12);
        assert_eq!(ahs.buf[0].left, Some(1));
        assert_eq!(ahs.buf[0].right, Some(2));
        assert_eq!(ahs.buf[2].left, Some(3));
        assert_eq!(ahs.buf[3].left, Some(5));
        assert_eq!(ahs.buf[3].right, Some(9));
        assert_eq!(ahs.buf[4].val, 10);
        assert!(!ahs.contains(&10));
        assert!(ahs.contains(&13));
        assert_eq!(ahs.buf[0].parent, None);
        assert_eq!(ahs.buf[1].parent, Some(0));
        assert_eq!(ahs.buf[2].parent, Some(0));
        assert_eq!(ahs.buf[3].parent, Some(2));
        assert_eq!(ahs.buf[4].parent, Some(3));
        assert_eq!(ahs.buf[5].parent, Some(3));
        assert_eq!(ahs.buf[6].parent, Some(1));
        assert_eq!(ahs.buf[7].parent, Some(1));
        assert_eq!(ahs.buf[8].parent, Some(2));
        assert_eq!(ahs.buf[9].parent, Some(3));
        assert_eq!(ahs.buf[10].parent, Some(6));
    }

    #[test]
    fn iter() {
        // Balanced tree from insert().
        //      2(0)
        //     /    \
        //   1(1)   3(2)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 512).unwrap();
        ahs.insert(1).unwrap();
        ahs.insert(2).unwrap();
        ahs.insert(3).unwrap();

        assert_eq!(
            ahs.iter().map(|node| node.val).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );

        // Empty tree.
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 16).unwrap();

        let vals: Vec<i32> = ahs.iter().map(|node| node.val).collect();
        assert_eq!(vals, Vec::<i32>::new());
        assert!(ahs.iter().next().is_none());

        // One element.
        // 42(0)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 16).unwrap();

        assert!(ahs.buf.push(Node::new(42, 0, None)).is_ok());
        ahs.len = 1;
        ahs.root = Some(0);

        assert_eq!(
            ahs.iter().map(|node| node.val).collect::<Vec<_>>(),
            vec![42]
        );

        let mut it = ahs.iter();
        assert_eq!(it.next().map(|node| node.val), Some(42));
        assert!(it.next().is_none());

        // Left chained.
        //   3(0)
        //   /
        // 2(1)
        // /
        // 1(2)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 16).unwrap();

        assert!(ahs.buf.push(Node::new(3, 2, None)).is_ok());
        assert!(ahs.buf.push(Node::new(2, 1, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(1, 0, Some(1))).is_ok());
        ahs.len = 3;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[1].left = Some(2);

        assert_eq!(
            ahs.iter().map(|node| node.val).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );

        // Right chained.
        // 1(0)
        //  \
        //   2(1)
        //    \
        //     3(2)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 16).unwrap();

        assert!(ahs.buf.push(Node::new(1, 2, None)).is_ok());
        assert!(ahs.buf.push(Node::new(2, 1, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(3, 0, Some(1))).is_ok());
        ahs.len = 3;
        ahs.root = Some(0);
        ahs.buf[0].right = Some(1);
        ahs.buf[1].right = Some(2);

        assert_eq!(
            ahs.iter().map(|node| node.val).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );

        // Left heavy.
        //      5(0)
        //     /    \
        //   3(1)   7(2)
        //   / \
        // 2(3) 4(4)
        // /
        // 1(5)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 16).unwrap();

        assert!(ahs.buf.push(Node::new(5, 3, None)).is_ok());
        assert!(ahs.buf.push(Node::new(3, 2, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(2, 1, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(4, 0, Some(1))).is_ok());
        assert!(ahs.buf.push(Node::new(1, 0, Some(3))).is_ok());
        ahs.len = 6;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[1].left = Some(3);
        ahs.buf[1].right = Some(4);
        ahs.buf[3].left = Some(5);

        assert_eq!(
            ahs.iter().map(|node| node.val).collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5, 7]
        );

        // Right heavy.
        //         5(0)
        //       /      \
        //    3(1)      7(2)
        //              /  \
        //            6(3) 8(4)
        //                    \
        //                    9(5)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 16).unwrap();

        assert!(ahs.buf.push(Node::new(5, 3, None)).is_ok());
        assert!(ahs.buf.push(Node::new(3, 0, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(7, 2, Some(0))).is_ok());
        assert!(ahs.buf.push(Node::new(6, 0, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(8, 1, Some(2))).is_ok());
        assert!(ahs.buf.push(Node::new(9, 0, Some(4))).is_ok());
        ahs.len = 6;
        ahs.root = Some(0);
        ahs.buf[0].left = Some(1);
        ahs.buf[0].right = Some(2);
        ahs.buf[2].left = Some(3);
        ahs.buf[2].right = Some(4);
        ahs.buf[4].right = Some(5);

        assert_eq!(
            ahs.iter().map(|node| node.val).collect::<Vec<_>>(),
            vec![3, 5, 6, 7, 8, 9]
        );

        // Repeated iteration after the first iteration completes.
        //      4(0)
        //    /      \
        //  2(1)     5(2)
        //  / \
        // 1(3) 3(4)
        let a = Arena::new(1024 * 32);
        let mut ahs: AAvlTreeSet<i32> = AAvlTreeSet::with_capacity(&a, 16).unwrap();
        ahs.insert(1).unwrap();
        ahs.insert(2).unwrap();
        ahs.insert(3).unwrap();
        ahs.insert(4).unwrap();
        ahs.insert(5).unwrap();

        let first: Vec<i32> = ahs.iter().map(|node| node.val).collect();
        let second: Vec<i32> = ahs.iter().map(|node| node.val).collect();

        assert_eq!(first, vec![1, 2, 3, 4, 5]);
        assert_eq!(second, first);
    }
}
