use std::alloc::Layout;
use std::ops::{Deref, DerefMut, Index, IndexMut};
use std::ptr::NonNull;
use std::slice;
use std::slice::SliceIndex;

use crate::arena::{Arena, ArenaErr};

const GROWTH_FACTOR: f64 = 1.6;

#[derive(Debug, PartialEq, Eq)]
pub enum ArenaVecErr {
    Realloc,
    OutOfIndex,
    Empty,
}

#[derive(Copy, Clone, Debug)]
pub struct Avec<'a, T> {
    buf: *mut T,
    len: usize,
    cap: usize,
    arena: &'a Arena,
}

impl<'a, T> Avec<'a, T> {
    pub fn new(arena: &'a Arena) -> Self {
        Self {
            buf: NonNull::dangling().as_ptr(),
            len: 0,
            cap: 0,
            arena,
        }
    }

    pub fn with_capacity(arena: &'a Arena, cap: usize) -> Result<Self, ArenaErr> {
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

    fn get_new_cap(cap: usize) -> usize {
        if cap == 0 {
            4
        } else {
            ((cap as f64 * GROWTH_FACTOR) as usize).max(cap + 1)
        }
    }

    pub(crate) fn grow(&mut self) -> Result<(), ArenaErr> {
        let new_cap = Self::get_new_cap(self.cap());
        let new_buf = self.arena.realloc(self.buf, self.len(), new_cap)?;

        self.buf = new_buf;
        self.cap = new_cap;

        Ok(())
    }

    pub(crate) fn grow_with_capacity(&mut self, new_cap: usize) -> Result<(), ArenaErr> {
        let new_buf = self.arena.realloc(self.buf, self.len(), new_cap)?;

        self.buf = new_buf;
        self.cap = new_cap;

        Ok(())
    }

    pub fn push(&mut self, item: T) -> Result<(), ArenaVecErr> {
        if self.cap() == self.len() {
            self.grow().map_err(|_| ArenaVecErr::Realloc)?;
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

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn as_slice(&self) -> &[T] {
        unsafe { slice::from_raw_parts(self.buf, self.len) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [T] {
        unsafe { slice::from_raw_parts_mut(self.buf, self.len) }
    }

    pub fn front(&self) -> Option<&T> {
        if self.is_empty() {
            return None;
        }
        Some(&self.as_slice()[0])
    }

    pub fn back(&self) -> Option<&T> {
        if self.is_empty() {
            return None;
        }
        let slice = self.as_slice();
        Some(&slice[slice.len() - 1])
    }
}

impl<'a, T> Avec<'a, T>
where
    T: Copy,
{
    pub fn pop(&mut self) -> Result<T, ArenaVecErr> {
        if self.is_empty() {
            return Err(ArenaVecErr::Empty);
        }

        unsafe {
            let ptr = self.buf.add(self.len() - 1);
            self.len = self.len() - 1;
            Ok(*ptr as T)
        }
    }

    pub fn fill(&mut self, val: T) {
        for i in 0..self.cap() {
            unsafe {
                self.buf.add(i).write(val);
            }
        }
        self.len = self.cap();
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
    fn new() {
        let a = Arena::new(64);
        let v: Avec<u32> = Avec::new(&a);
        assert_eq!(v.len, 0);
        assert_eq!(v.cap, 0);
        assert_eq!(v.arena.len(), 0);
    }

    #[test]
    fn with_capacity_zero() {
        let a = Arena::new(64);
        let v: Avec<u64> = Avec::with_capacity(&a, 0).unwrap();
        assert_eq!(v.len, 0);
        assert_eq!(v.cap, 0);
        assert_eq!(v.arena.len(), 0);
    }

    #[test]
    fn with_capacity() {
        let a = Arena::new(64);
        let v: Avec<u64> = Avec::with_capacity(&a, 4).unwrap();
        assert_eq!(v.len, 0);
        assert_eq!(v.cap, 4);
        assert_eq!((v.buf as usize) % align_of::<u64>(), 0);
        assert!(v.arena.len() >= 4 * size_of::<u64>());
    }

    #[test]
    fn with_capacity_alignment() {
        let a = Arena::new(64);
        a.alloc(1u8).unwrap();

        let v: Avec<u64> = Avec::with_capacity(&a, 2).unwrap();
        assert_eq!(v.len, 0);
        assert_eq!(v.cap, 2);
        assert_eq!((v.buf as usize) % align_of::<u64>(), 0);
    }

    #[test]
    fn with_capacity_oom() {
        let a = Arena::new(16);
        let res: Result<Avec<u64>, ArenaErr> = Avec::with_capacity(&a, 4);
        assert!(matches!(res, Err(ArenaErr::Oom)));
    }

    #[test]
    fn with_capacity_layout_overflow() {
        let a = Arena::new(64);
        let res: Result<Avec<u64>, ArenaErr> = Avec::with_capacity(&a, usize::MAX);
        assert!(matches!(res, Err(ArenaErr::Alloc)));
    }

    #[test]
    fn get() {
        let a = Arena::new(64);
        let mut a: Avec<i32> = Avec::new(&a);
        assert_eq!(a.get(2), Err(ArenaVecErr::OutOfIndex));

        let _ = a.push(1);
        assert_eq!(a.get(0), Ok(&1));
        assert_eq!(a.get(2), Err(ArenaVecErr::OutOfIndex));
    }

    #[test]
    fn empty_realloc() {
        let a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&a);

        let res = v.push(2);
        assert_eq!(res, Ok(()));
    }

    #[test]
    fn full_realloc() {
        let a = Arena::new(64);
        let mut v: Avec<i32> = Avec::with_capacity(&a, 2).unwrap();

        let _ = v.push(2);
        let _ = v.push(2);
        let res = v.push(2);
        assert_eq!(res, Ok(()));
    }

    #[test]
    fn push_empty() {
        let a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&a);

        v.push(2).unwrap();
        assert_eq!(v.get(0).unwrap(), &2);
    }

    #[test]
    fn push_full() {
        let a = Arena::new(64);
        let mut v: Avec<i32> = Avec::with_capacity(&a, 2).unwrap();

        v.push(2).unwrap();
        v.push(2).unwrap();
        v.push(2).unwrap();
        assert_eq!(v.get(2).unwrap(), &2);
    }

    #[test]
    fn pop_empty() {
        let a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&a);
        assert_eq!(v.pop(), Err(ArenaVecErr::Empty));
    }

    #[test]
    fn pop_nonempty() {
        let a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&a);
        v.push(1).unwrap();
        assert_eq!(v.pop(), Ok(1));
    }

    #[test]
    fn slice_empty() {
        let a = Arena::new(64);
        let v: Avec<i32> = Avec::new(&a);
        assert_eq!(v.as_slice(), []);
    }

    #[test]
    fn slice_mut_empty() {
        let a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&a);
        assert_eq!(v.as_mut_slice(), []);
    }

    #[test]
    fn slice_nonempty() {
        let a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&a);
        v.push(1).unwrap();
        assert_eq!(v.as_slice(), [1]);
    }

    #[test]
    fn mut_slice_nonempty() {
        let a = Arena::new(64);
        let mut v: Avec<i32> = Avec::new(&a);
        v.push(1).unwrap();
        assert_eq!(v.as_mut_slice(), [1]);
    }

    #[test]
    fn grow() {
        let a = Arena::new(1024);
        let orig_cap = 4usize;
        let mut v: Avec<i32> = Avec::with_capacity(&a, orig_cap).unwrap();
        let res = v.grow();
        assert!(res.is_ok());
        assert_eq!(v.cap(), Avec::<i32>::get_new_cap(orig_cap));
    }

    #[test]
    fn grow_with_capacity() {
        let a = Arena::new(1024);
        let orig_cap = 4usize;
        let mut v: Avec<i32> = Avec::with_capacity(&a, orig_cap).unwrap();
        let new_cap = Avec::<i32>::get_new_cap(orig_cap);
        let res = v.grow_with_capacity(new_cap);
        assert!(res.is_ok());
        assert_eq!(v.cap(), new_cap);
    }

    #[test]
    fn fill() {
        let a = Arena::new(1024);
        let mut v: Avec<i32> = Avec::with_capacity(&a, 4).unwrap();
        v.fill(3);
        for i in 0..v.cap() {
            assert_eq!(v[i], 3);
        }
    }

    #[test]
    fn front() {
        let a = Arena::new(1024);
        let mut v: Avec<i32> = Avec::with_capacity(&a, 4).unwrap();
        assert_eq!(v.front(), None);

        v.push(1).unwrap();
        assert_eq!(v.front(), Some(&1));

        v.push(2).unwrap();
        assert_eq!(v.front(), Some(&1));
    }

    #[test]
    fn back() {
        let a = Arena::new(1024);
        let mut v: Avec<i32> = Avec::with_capacity(&a, 4).unwrap();
        assert_eq!(v.back(), None);

        v.push(1).unwrap();
        assert_eq!(v.back(), Some(&1));

        v.push(2).unwrap();
        assert_eq!(v.back(), Some(&2));
    }
}
