use crate::arena::*;

struct Node<'a, T> {
    val: T,
    left: Option<&'a mut Node<'a, T>>,
    right: Option<&'a mut Node<'a, T>>,
}

impl<'a, T> Node<'a, T>
where
    T: PartialOrd + PartialEq,
{
    fn new(val: T) -> Self {
        Self {
            val,
            left: None,
            right: None,
        }
    }
}

struct ABtreeSet<'a, T> {
    root: Option<&'a mut Node<'a, T>>,
    arena: &'a Arena,
    len: usize,
    max_height: usize,
}

impl<'a, T> ABtreeSet<'a, T>
where
    T: PartialOrd + PartialEq,
{
    fn new(arena: &'a Arena) -> Self {
        Self {
            root: None,
            arena,
            len: 0,
            max_height: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    fn insert_at(
        curr_node: &mut Option<&mut Node<'a, T>>,
        ele: T,
        arena: &'a Arena,
        curr_height: usize,
    ) -> Result<usize, ArenaErr> {
        match curr_node {
            None => {
                *curr_node = Some(arena.alloc(Node::new(ele))?);
                Ok(curr_height)
            }

            Some(node) => {
                if ele < node.val {
                    Self::insert_at(&mut node.left, ele, arena, curr_height + 1)
                } else {
                    Self::insert_at(&mut node.right, ele, arena, curr_height + 1)
                }
            }
        }
    }

    pub fn insert(&mut self, ele: T) -> Result<(), ArenaErr> {
        if self.contains(&ele) {
            return Ok(());
        }

        let height = Self::insert_at(&mut self.root, ele, self.arena, 0)?;
        self.max_height = self.max_height.max(height);
        self.len += 1;

        Ok(())
    }

    fn check_contains(curr_node: &Option<&'a mut Node<'a, T>>, ele: &T) -> bool {
        match curr_node {
            None => false,
            Some(node) => {
                if &node.val == ele {
                    return true;
                }

                if ele < &node.val {
                    Self::check_contains(&node.left, ele)
                } else {
                    Self::check_contains(&node.right, ele)
                }
            }
        }
    }

    pub fn contains(&mut self, ele: &T) -> bool {
        if self.root.is_none() {
            return false;
        }

        Self::check_contains(&self.root, ele)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn insert() {
        let a = Arena::new(1024);
        let mut ahs: ABtreeSet<i32> = ABtreeSet::new(&a);

        let res_empty = ahs.insert(2);
        assert!(res_empty.is_ok());
        assert_eq!(ahs.len(), 1);
        assert_eq!(ahs.max_height, 0);

        let res_non_empty = ahs.insert(1);
        assert!(res_non_empty.is_ok());
        assert_eq!(ahs.len(), 2);
        assert_eq!(ahs.max_height, 1);

        let res_non_empty = ahs.insert(3);
        assert!(res_non_empty.is_ok());
        assert_eq!(ahs.len(), 3);
        assert_eq!(ahs.max_height, 1);

        let res_non_empty = ahs.insert(4);
        assert!(res_non_empty.is_ok());
        assert_eq!(ahs.len(), 4);
        assert_eq!(ahs.max_height, 2);

        let repeating = ahs.insert(1);
        assert!(repeating.is_ok());
        assert_eq!(ahs.len(), 4);
        assert_eq!(ahs.max_height, 2);
    }

    #[test]
    fn contains() {
        let a = Arena::new(64);
        let mut ahs: ABtreeSet<i32> = ABtreeSet::new(&a);
        assert!(!ahs.contains(&1));
        ahs.insert(1).unwrap();
        assert!(ahs.contains(&1));
    }
}
