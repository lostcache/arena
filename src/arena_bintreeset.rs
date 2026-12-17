use crate::{
    arena::*,
    arena_vec::{ArenaVecErr, Avec},
};

struct Node<T> {
    val: T,
    left: Option<usize>,
    right: Option<usize>,
    height: i32,
}

impl<T> Node<T>
where
    T: PartialOrd + PartialEq,
{
    fn new(val: T, height: i32) -> Self {
        Self {
            val,
            left: None,
            right: None,
            height,
        }
    }
}

struct ABinTreeSet<'a, T> {
    root: Option<usize>,
    buf: Avec<'a, Node<T>>,
    len: usize,
}

impl<'a, T> ABinTreeSet<'a, T>
where
    T: PartialOrd + PartialEq,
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
        curr_node_idx: Option<usize>,
        ele: T,
        curr_height: i32,
        buf: &mut Avec<'a, Node<T>>,
    ) -> Result<Option<usize>, ArenaVecErr> {
        match curr_node_idx {
            None => {
                buf.push(Node::new(ele, curr_height))?;
                Ok(Some(buf.len() - 1))
            }

            Some(node_idx) => {
                let left = buf[node_idx].left;
                let right = buf[node_idx].left;
                if ele < buf[node_idx].val {
                    buf[node_idx].left = Self::insert_at(left, ele, curr_height + 1, buf)?;
                } else {
                    buf[node_idx].left = Self::insert_at(right, ele, curr_height + 1, buf)?;
                }

                Ok(Some(node_idx))
            }
        }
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

        let idx =
            Self::insert_at(self.root, ele, 0, &mut self.buf).map_err(|_| ArenaErr::Realloc)?;
        if self.len == 0 {
            self.root = idx;
        }
        self.len += 1;

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn with_capacity() {
        let a = Arena::new(1024);
        let ahs: Result<ABinTreeSet<i32>, ArenaErr> = ABinTreeSet::with_capacity(&a, 1024);
        assert!(!ahs.is_ok());
        let ahs: Result<ABinTreeSet<i32>, ArenaErr> = ABinTreeSet::with_capacity(&a, 2);
        assert!(ahs.is_ok());
    }

    #[test]
    fn contains() {
        let a = Arena::new(1024);
        let mut ahs: ABinTreeSet<i32> = ABinTreeSet::with_capacity(&a, 16).unwrap();
        assert!(!ahs.contains(&1));
        ahs.insert(1).unwrap();
        assert!(ahs.contains(&1));
    }

    #[test]
    fn insert() {
        let a = Arena::new(1024 * 32);
        let mut ahs: ABinTreeSet<i32> = ABinTreeSet::with_capacity(&a, 512).unwrap();

        let res_empty = ahs.insert(2);
        assert!(res_empty.is_ok());
        assert_eq!(ahs.len(), 1);

        let res_non_empty = ahs.insert(1);
        assert!(res_non_empty.is_ok());
        assert_eq!(ahs.len(), 2);

        let res_non_empty = ahs.insert(3);
        assert!(res_non_empty.is_ok());
        assert_eq!(ahs.len(), 3);

        let res_non_empty = ahs.insert(4);
        assert!(res_non_empty.is_ok());
        assert_eq!(ahs.len(), 4);

        let repeating = ahs.insert(1);
        assert!(repeating.is_ok());
        assert_eq!(ahs.len(), 4);
    }
}
