use crate::{
    arena::{Arena, ArenaErr},
    arena_vec::Avec,
};

use std::fmt::Debug;

const ORDER: usize = 8;

#[derive(Debug)]
struct Node<'a, T> {
    parent_idx: Option<usize>,
    vals: Avec<'a, T>,
    children: Avec<'a, Option<usize>>,
    is_leaf: bool,
}

impl<'a, T> Node<'a, T>
where
    T: PartialEq + PartialOrd + Clone,
{
    pub fn new(
        arena: &'a Arena,
        val: T,
        cap: usize,
        parent_idx: Option<usize>,
    ) -> Result<Self, ArenaErr> {
        let mut node = Self {
            vals: Avec::with_capacity(arena, cap - 1)?,
            children: Avec::with_capacity(arena, cap)?,
            is_leaf: false,
            parent_idx,
        };
        node.vals.push(val).map_err(|_| ArenaErr::Realloc)?;
        node.children.fill(None);
        Ok(node)
    }

    pub fn is_full(&self) -> bool {
        self.children.len() == self.children.cap()
    }

    pub fn is_empty(&self) -> bool {
        self.children.iter().all(|ele| ele.is_none())
    }

    pub fn contains(&self, val: &T) -> bool {
        self.vals.iter().any(|ele| ele == val)
    }
}

struct ABTreeSet<'a, T> {
    arena: &'a Arena,
    root: Option<usize>,
    nodes: Avec<'a, Node<'a, T>>,
}

impl<'a, T> ABTreeSet<'a, T>
where
    T: PartialEq + PartialOrd + Clone + Debug,
{
    fn with_capacity(arena: &'a Arena, cap: usize) -> Result<Self, ArenaErr> {
        Ok(Self {
            arena,
            root: None,
            nodes: Avec::with_capacity(arena, cap)?,
        })
    }

    fn split_node(curr_node_idx: usize, parent_idx: Option<usize>) -> Result<(), ArenaErr> {
        Ok(())
    }

    fn get_insert_idx(vals: &[T], val: &T) -> usize {
        assert!(!vals.is_empty());
        if val < &vals[0] {
            return 0;
        }

        for i in 1..vals.len() {
            if val > &vals[i - 1] && val < &vals[i] {
                return i;
            }
        }

        vals.len()
    }

    fn shift_right(vals: &mut Avec<T>, idx: usize) -> Result<(), ArenaErr> {
        assert!(!vals.is_empty());
        let last_ele = vals.back().unwrap().clone();
        vals.push(last_ele).map_err(|_| ArenaErr::Alloc)?;

        for i in (idx + 1..vals.len() - 1).rev() {
            let prev = vals[i - 1].clone();
            vals[i] = prev;
        }

        Ok(())
    }

    fn insert_at_leaf(
        node: &mut Node<'a, T>,
        insert_idx: usize,
        insert_val: T,
    ) -> Result<(), ArenaErr> {
        if insert_idx < node.vals.len() {
            Self::shift_right(&mut node.vals, insert_idx)?;
            node.vals[insert_idx] = insert_val;
        } else {
            node.vals.push(insert_val).map_err(|_| ArenaErr::Alloc)?;
        }
        Ok(())
    }

    fn insert_at(
        &mut self,
        curr_node_idx: usize,
        insert_val: T,
        parent_idx: Option<usize>,
    ) -> Result<(), ArenaErr> {
        if self.nodes[curr_node_idx].contains(&insert_val) {
            return Ok(());
        }

        let insert_idx = Self::get_insert_idx(&self.nodes[curr_node_idx].vals, &insert_val);
        if self.nodes[curr_node_idx].is_leaf {
            if self.nodes[curr_node_idx].is_full() {
                Self::split_node(curr_node_idx, parent_idx)?;
            }
            Self::insert_at_leaf(&mut self.nodes[curr_node_idx], insert_idx, insert_val)?;
        } else {
            self.insert_at(insert_idx, insert_val, Some(curr_node_idx))?;
        }

        Ok(())
    }

    fn insert(&mut self, item: T) -> Result<(), ArenaErr> {
        if self.root.is_none() {
            let node_idx = self.nodes.len();
            self.nodes
                .push(Node::new(self.arena, item, ORDER, None)?)
                .map_err(|_| ArenaErr::Realloc)?;
            self.root = Some(node_idx);
            return Ok(());
        }

        self.insert_at(self.root.unwrap(), item, None)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_insert_idx() {
        let vals = Vec::from([2, 4, 6]);
        assert_eq!(ABTreeSet::get_insert_idx(&vals, &1), 0);
        assert_eq!(ABTreeSet::get_insert_idx(&vals, &3), 1);
        assert_eq!(ABTreeSet::get_insert_idx(&vals, &5), 2);
        assert_eq!(ABTreeSet::get_insert_idx(&vals, &7), 3);
    }

    #[test]
    fn shift_right() {
        let arena = Arena::new(1024);
        let mut vals: Avec<i32> = Avec::with_capacity(&arena, 10).unwrap();
        vals.push(1).unwrap();
        vals.push(2).unwrap();
        vals.push(3).unwrap();
        ABTreeSet::shift_right(&mut vals, 0).unwrap();
        for i in 1..=3 {
            assert_eq!(vals[i], i as i32);
        }

        let mut vals: Avec<i32> = Avec::with_capacity(&arena, 10).unwrap();
        vals.push(1).unwrap();
        vals.push(2).unwrap();
        vals.push(3).unwrap();
        ABTreeSet::shift_right(&mut vals, 3).unwrap();
        for i in 0..3 {
            assert_eq!(vals[i], (i + 1) as i32);
        }

        let mut vals: Avec<i32> = Avec::with_capacity(&arena, 10).unwrap();
        vals.push(1).unwrap();
        vals.push(2).unwrap();
        vals.push(3).unwrap();
        ABTreeSet::shift_right(&mut vals, 1).unwrap();
        assert_eq!(vals[0], 1);
        assert_eq!(vals[2], 2);
        assert_eq!(vals[3], 3);
    }

    #[test]
    fn insert_at_leaf() {
        let arena = Arena::new(1024);
        let mut node: Node<i32> = Node::new(&arena, 2, ORDER, None).unwrap();
        assert!(ABTreeSet::insert_at_leaf(&mut node, 0, 1).is_ok());
        assert_eq!(node.vals[0], 1);
        assert_eq!(node.vals[1], 2);
        assert!(ABTreeSet::insert_at_leaf(&mut node, 2, 3).is_ok());
        assert_eq!(node.vals[2], 3);
    }
}
