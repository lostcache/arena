use std::alloc::Layout;
use std::ptr::NonNull;

use crate::arena::{Arena, ArenaErr};

struct Vec<'a, T> {
    buf: *mut T,
    len: usize,
    cap: usize,
    arena: &'a mut Arena,
}

impl<'a, T> Vec<'a, T> {
    fn new(arena: &'a mut Arena) -> Self {
        Self {
            buf: NonNull::dangling().as_ptr(),
            len: 0,
            cap: 0,
            arena,
        }
    }

    fn with_capacity(arena: &'a mut Arena, cap: usize) -> Result<Self, ArenaErr> {
        if cap == 0 {
            return Ok(Self::new(arena));
        }

        let layout = Layout::array::<T>(cap).map_err(|_| ArenaErr::Alloc)?;
        let buf = arena.alloc_layout(layout)? as *mut T;

        Ok(Vec {
            buf,
            len: 0,
            cap,
            arena,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vec_new() {
        let mut a = Arena::new(64);
        let v: Vec<u32> = Vec::new(&mut a);
        assert_eq!(v.len, 0);
        assert_eq!(v.cap, 0);
        assert_eq!(v.arena.len(), 0);
    }

    #[test]
    fn test_vec_with_capacity_zero() {
        let mut a = Arena::new(64);
        let v: Vec<u64> = Vec::with_capacity(&mut a, 0).unwrap();
        assert_eq!(v.len, 0);
        assert_eq!(v.cap, 0);
        assert_eq!(v.arena.len(), 0);
    }

    #[test]
    fn test_vec_with_capacity() {
        let mut a = Arena::new(64);
        let v: Vec<u64> = Vec::with_capacity(&mut a, 4).unwrap();
        assert_eq!(v.len, 0);
        assert_eq!(v.cap, 4);
        assert_eq!((v.buf as usize) % align_of::<u64>(), 0);
        assert!(v.arena.len() >= 4 * size_of::<u64>());
    }

    #[test]
    fn test_vec_with_capacity_alignment() {
        let mut a = Arena::new(64);
        a.alloc(1u8).unwrap();

        let v: Vec<u64> = Vec::with_capacity(&mut a, 2).unwrap();
        assert_eq!(v.len, 0);
        assert_eq!(v.cap, 2);
        assert_eq!((v.buf as usize) % align_of::<u64>(), 0);
    }

    #[test]
    fn test_vec_with_capacity_oom() {
        let mut a = Arena::new(16);
        let res: Result<Vec<u64>, ArenaErr> = Vec::with_capacity(&mut a, 4);
        assert!(matches!(res, Err(ArenaErr::Oom)));
    }

    #[test]
    fn test_vec_with_capacity_layout_overflow() {
        let mut a = Arena::new(64);
        let res: Result<Vec<u64>, ArenaErr> = Vec::with_capacity(&mut a, usize::MAX);
        assert!(matches!(res, Err(ArenaErr::Alloc)));
    }
}
