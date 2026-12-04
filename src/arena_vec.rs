use std::alloc::Layout;
use std::ops::{Deref, DerefMut, Index, IndexMut};
use std::ptr::NonNull;
use std::slice;
use std::slice::SliceIndex;

use crate::arena::{Arena, ArenaErr};

#[derive(Debug, PartialEq, Eq)]
enum ArenaVecErr {
    Realloc,
    OutOfIndex,
    Empty,
}

pub struct Avec<'a, T> {
    buf: *mut T,
    len: usize,
    cap: usize,
    arena: &'a mut Arena,
}

impl<'a, T> Avec<'a, T>
where
    T: Copy,
{
    pub fn new(arena: &'a mut Arena) -> Self {
        Self {
            buf: NonNull::dangling().as_ptr(),
            len: 0,
            cap: 0,
            arena,
        }
    }

    pub fn with_capacity(arena: &'a mut Arena, cap: usize) -> Result<Self, ArenaErr> {
        if cap == 0 {
            return Ok(Self::new(arena));
        }

        let layout = Layout::array::<T>(cap).map_err(|_| ArenaErr::Alloc)?;
        let buf = arena.alloc_layout(layout)? as *mut T;

        Ok(Avec {
            buf,
            len: 0,
            cap,
            arena,
        })
    }

    fn realloc(&mut self) -> Result<(), ArenaVecErr> {
        let new_cap = if self.cap == 0 {
            4
        } else {
            ((self.cap as f64 * 1.6) as usize).max(self.cap + 1)
        };

        let layout = Layout::array::<T>(new_cap).map_err(|_| ArenaVecErr::Realloc)?;
        let new_buf = self
            .arena
            .alloc_layout(layout)
            .map_err(|_| ArenaVecErr::Realloc)?
            .cast::<T>();

        unsafe {
            std::ptr::copy_nonoverlapping(self.buf, new_buf, self.len);
        }

        self.buf = new_buf;
        self.cap = new_cap;

        Ok(())
    }

    pub fn push(&mut self, item: T) -> Result<(), ArenaVecErr> {
        if self.cap() == self.len() {
            self.realloc()?;
        }

        unsafe {
            self.buf.add(self.len).write(item);
        }
        self.len += 1;
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn cap(&self) -> usize {
        self.cap
    }

    pub fn get(&self, idx: usize) -> Result<&T, ArenaVecErr> {
        if idx >= self.len() {
            return Err(ArenaVecErr::OutOfIndex);
        }

        unsafe { Ok(&*self.buf.add(idx)) }
    }

    pub fn pop(&mut self) -> Result<T, ArenaVecErr> {
        if self.len() == 0 {
            return Err(ArenaVecErr::Empty);
        }

        unsafe {
            let ptr = self.buf.add(self.len() - 1);
            self.len = self.len() - 1;
            Ok(*ptr as T)
        }
    }
}

impl<'a, T> Avec<'a, T> {
    pub fn as_slice(&self) -> &[T] {
        unsafe { slice::from_raw_parts(self.buf, self.len) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [T] {
        unsafe { slice::from_raw_parts_mut(self.buf, self.len) }
    }
}

impl<'a, T, I: SliceIndex<[T]>> Index<I> for Avec<'a, T> {
    type Output = I::Output;

    fn index(&self, idx: I) -> &Self::Output {
        Index::index(self.as_slice(), idx)
    }
}

impl<'a, T, I: SliceIndex<[T]>> IndexMut<I> for Avec<'a, T> {
    fn index_mut(&mut self, idx: I) -> &mut Self::Output {
        IndexMut::index_mut(self.as_mut_slice(), idx)
    }
}

impl<'a, T> Deref for Avec<'a, T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<'a, T> DerefMut for Avec<'a, T> {
    fn deref_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<'a, 'b, T> IntoIterator for &'b Avec<'a, T> {
    type Item = &'b T;
    type IntoIter = slice::Iter<'b, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl<'a, 'b, T> IntoIterator for &'b mut Avec<'a, T> {
    type Item = &'b mut T;
    type IntoIter = slice::IterMut<'b, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_mut_slice().iter_mut()
    }
}

impl<'a, T: Copy + 'a> IntoIterator for Avec<'a, T> {
    type Item = T;
    type IntoIter = std::iter::Copied<slice::Iter<'a, T>>;

    fn into_iter(self) -> Self::IntoIter {
        unsafe { slice::from_raw_parts(self.buf, self.len) }
            .iter()
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vec_new() {
        let mut a = Arena::new(64);
        let v: Avec<u32> = Avec::new(&mut a);
        assert_eq!(v.len, 0);
        assert_eq!(v.cap, 0);
        assert_eq!(v.arena.len(), 0);
    }

    #[test]
    fn vec_with_capacity_zero() {
        let mut a = Arena::new(64);
        let v: Avec<u64> = Avec::with_capacity(&mut a, 0).unwrap();
        assert_eq!(v.len, 0);
        assert_eq!(v.cap, 0);
        assert_eq!(v.arena.len(), 0);
    }

    #[test]
    fn vec_with_capacity() {
        let mut a = Arena::new(64);
        let v: Avec<u64> = Avec::with_capacity(&mut a, 4).unwrap();
        assert_eq!(v.len, 0);
        assert_eq!(v.cap, 4);
        assert_eq!((v.buf as usize) % align_of::<u64>(), 0);
        assert!(v.arena.len() >= 4 * size_of::<u64>());
    }

    #[test]
    fn vec_with_capacity_alignment() {
        let mut a = Arena::new(64);
        a.alloc(1u8).unwrap();

        let v: Avec<u64> = Avec::with_capacity(&mut a, 2).unwrap();
        assert_eq!(v.len, 0);
        assert_eq!(v.cap, 2);
        assert_eq!((v.buf as usize) % align_of::<u64>(), 0);
    }

    #[test]
    fn vec_with_capacity_oom() {
        let mut a = Arena::new(16);
        let res: Result<Avec<u64>, ArenaErr> = Avec::with_capacity(&mut a, 4);
        assert!(matches!(res, Err(ArenaErr::Oom)));
    }

    #[test]
    fn vec_with_capacity_layout_overflow() {
        let mut a = Arena::new(64);
        let res: Result<Avec<u64>, ArenaErr> = Avec::with_capacity(&mut a, usize::MAX);
        assert!(matches!(res, Err(ArenaErr::Alloc)));
    }

    #[test]
    fn vec_get() {
        let mut a = Arena::new(64);
        let mut a: Avec<i32> = Avec::new(&mut a);
        assert_eq!(a.get(2), Err(ArenaVecErr::OutOfIndex));

        let _ = a.push(1);
        assert_eq!(a.get(0), Ok(&1));
        assert_eq!(a.get(2), Err(ArenaVecErr::OutOfIndex));
    }

    #[test]
    fn vec_empty_realloc() {
        let mut a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&mut a);

        let res = v.push(2);
        assert_eq!(res, Ok(()));
    }

    #[test]
    fn vec_full_realloc() {
        let mut a = Arena::new(64);
        let mut v: Avec<i32> = Avec::with_capacity(&mut a, 2).unwrap();

        let _ = v.push(2);
        let _ = v.push(2);
        let res = v.push(2);
        assert_eq!(res, Ok(()));
    }

    #[test]
    fn vec_push_empty() {
        let mut a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&mut a);

        v.push(2).unwrap();
        assert_eq!(v.get(0).unwrap(), &2);
    }

    #[test]
    fn vec_push_full() {
        let mut a = Arena::new(64);
        let mut v: Avec<i32> = Avec::with_capacity(&mut a, 2).unwrap();

        v.push(2).unwrap();
        v.push(2).unwrap();
        v.push(2).unwrap();
        assert_eq!(v.get(2).unwrap(), &2);
    }

    #[test]
    fn vec_pop_empty() {
        let mut a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&mut a);
        assert_eq!(v.pop(), Err(ArenaVecErr::Empty));
    }

    #[test]
    fn vec_pop_nonempty() {
        let mut a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&mut a);
        v.push(1).unwrap();
        assert_eq!(v.pop(), Ok(1));
    }

    #[test]
    fn vec_slice_empty() {
        let mut a = Arena::new(64);
        let v: Avec<i32> = Avec::new(&mut a);
        assert_eq!(v.as_slice(), []);
    }

    #[test]
    fn vec_slice_mut_empty() {
        let mut a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&mut a);
        assert_eq!(v.as_mut_slice(), []);
    }

    #[test]
    fn vec_slice_nonempty() {
        let mut a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&mut a);
        v.push(1).unwrap();
        assert_eq!(v.as_slice(), [1]);
    }

    #[test]
    fn vec_mut_slice_nonempty() {
        let mut a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&mut a);
        v.push(1).unwrap();
        assert_eq!(v.as_mut_slice(), [1]);
    }
}
