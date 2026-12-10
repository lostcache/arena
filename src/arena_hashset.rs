use std::hash::Hash;

use crate::arena::{Arena, ArenaErr};
use crate::arena_vec::Avec;

const GROUP_SIZE: u32 = 15;
const METADATA_WORD_SIZE_BYTES: usize = 16;

struct AHashSet<'a, T> {
    arena: &'a Arena,
    len: usize,
    cap: usize,
    metadata_vec: Avec<'a, u8>,
    data_vec: Avec<'a, T>,
    hasher: foldhash::fast::RandomState,
}

impl<'a, T> AHashSet<'a, T>
where
    T: Copy + PartialEq + Hash + Default,
{
    fn init_data(&mut self) {
        self.metadata_vec.fill(0);
        self.data_vec.fill(T::default());
    }

    fn with_capacity(arena: &'a Arena, cap: usize) -> Result<Self, ArenaErr> {
        let mut n_groups = cap.div_ceil(GROUP_SIZE as usize);
        n_groups = Self::round_up_to_pow_2(n_groups);
        let metadata_vec = Avec::with_capacity(arena, n_groups * METADATA_WORD_SIZE_BYTES)?;
        let data_vec: Avec<T> = Avec::with_capacity(arena, n_groups * GROUP_SIZE as usize)?;
        let mut res = Self {
            metadata_vec,
            len: 0,
            cap,
            arena,
            data_vec,
            hasher: foldhash::fast::RandomState::default(),
        };
        res.init_data();
        Ok(res)
    }

    fn cap(&self) -> usize {
        self.cap
    }

    fn round_up_to_pow_2(n: usize) -> usize {
        if n <= 1 {
            1
        } else {
            1usize << (usize::BITS - (n - 1).leading_zeros())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_capacity() {
        let arena = Arena::new(1024);
        let res = AHashSet::<i32>::with_capacity(&arena, 32);
        assert!(res.is_ok());
        let hm = res.unwrap();
        assert_eq!(hm.cap(), 32);
    }
}
