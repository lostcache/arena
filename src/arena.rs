use std::alloc::Layout;
use std::cell::{Cell, UnsafeCell};

#[derive(Debug, PartialEq, Eq)]
pub enum ArenaErr {
    Alloc,
    Oom,
    Realloc,
}

#[derive(Debug)]
pub struct Arena {
    buf: UnsafeCell<Vec<u8>>,
    next: Cell<usize>,
    cap: usize,
}

impl Arena {
    pub fn new(cap: usize) -> Self {
        Arena {
            buf: UnsafeCell::new(Vec::with_capacity(cap)),
            next: Cell::new(0),
            cap,
        }
    }

    pub fn cap(&self) -> usize {
        self.cap
    }

    pub fn len(&self) -> usize {
        self.next.get()
    }

    pub(crate) fn alloc_layout(&self, layout: std::alloc::Layout) -> Result<*mut u8, ArenaErr> {
        let unaligned_ptr = unsafe { (*self.buf.get()).as_mut_ptr().add(self.next.get()) };
        let padding = unaligned_ptr.align_offset(layout.align());

        let new_next = self
            .next
            .get()
            .checked_add(padding)
            .and_then(|n| n.checked_add(layout.size()))
            .ok_or(ArenaErr::Oom)?;

        if new_next > self.cap {
            return Err(ArenaErr::Oom);
        }

        self.next.set(new_next);

        Ok(unsafe { unaligned_ptr.add(padding) })
    }

    pub fn alloc<T>(&mut self, item: T) -> Result<&mut T, ArenaErr> {
        let ptr = self.alloc_layout(std::alloc::Layout::new::<T>())? as *mut T;
        unsafe {
            ptr.write(item);
            Ok(&mut *ptr)
        }
    }

    pub fn realloc<T>(
        &self,
        old_ptr: *mut T,
        old_cap: usize,
        new_cap: usize,
    ) -> Result<*mut T, ArenaErr> {
        let layout = Layout::array::<T>(new_cap).map_err(|_| ArenaErr::Realloc)?;
        let new_ptr_raw = self.alloc_layout(layout)?;
        let new_ptr = new_ptr_raw.cast::<T>();

        unsafe {
            std::ptr::copy_nonoverlapping(old_ptr, new_ptr, old_cap);
        }

        Ok(unsafe { &mut *new_ptr })
    }

    pub fn reset(&mut self) {
        *self.next.get_mut() = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::alloc::Layout;

    #[test]
    fn arena_new() {
        let a = Arena::new(10);
        assert_eq!(a.cap(), 10);
        assert_eq!(a.len(), 0);
    }

    #[test]
    fn arena_alloc_and_mutate() {
        let mut a = Arena::new(64);
        let x = a.alloc(42u32).unwrap();
        assert_eq!(*x, 42);
        *x = 99;
        assert_eq!(*x, 99);
        assert!(a.len() >= size_of::<u32>());

        #[derive(Debug, PartialEq)]
        struct Point {
            x: i32,
            y: i32,
        }

        let p = a.alloc(Point { x: 1, y: 2 }).unwrap();
        assert_eq!(*p, Point { x: 1, y: 2 });
        p.x = 10;
        p.y = 20;
        assert_eq!(*p, Point { x: 10, y: 20 });
    }

    #[test]
    fn arena_alloc_alignment() {
        #[repr(align(16))]
        #[derive(Debug, PartialEq)]
        struct Align16(u64);

        let mut a = Arena::new(64);
        let b = a.alloc(7u8).unwrap();
        assert_eq!(*b, 7);

        let v = a.alloc(123u64).unwrap();
        assert_eq!(*v, 123);
        assert_eq!((v as *const u64 as usize) % align_of::<u64>(), 0);

        let _ = a.alloc(1u8).unwrap();
        let aligned = a.alloc(Align16(456)).unwrap();
        assert_eq!(*aligned, Align16(456));
        assert_eq!((aligned as *const Align16 as usize) % 16, 0);
    }

    #[test]
    fn arena_alloc_oom() {
        let mut a = Arena::new(8);
        assert!(a.alloc(1u32).is_ok());
        let len_before = a.len();

        assert_eq!(a.alloc(2u64), Err(ArenaErr::Oom));
        assert_eq!(a.len(), len_before);
    }

    #[test]
    fn arena_alloc_zst() {
        let mut a = Arena::new(0);
        let unit = a.alloc(()).unwrap();
        assert_eq!(*unit, ());
        assert_eq!(a.len(), 0);
    }

    #[test]
    fn arena_alloc_layout() {
        let a = Arena::new(64);
        let layout = Layout::array::<u64>(4).unwrap();
        let ptr = a.alloc_layout(layout).unwrap();
        assert_eq!((ptr as usize) % align_of::<u64>(), 0);
        assert!(a.len() >= layout.size());

        let too_big = Layout::array::<u64>(10).unwrap();
        assert_eq!(a.alloc_layout(too_big), Err(ArenaErr::Oom));
    }

    #[test]
    fn arena_reset() {
        let mut a = Arena::new(8);
        assert!(a.alloc([1u8; 8]).is_ok());
        assert_eq!(a.alloc(2u8), Err(ArenaErr::Oom));

        a.reset();
        assert_eq!(a.len(), 0);

        let v = a.alloc([9u8; 8]).unwrap();
        assert_eq!(*v, [9u8; 8]);
    }

    #[test]
    fn realloc() {
        let mut a = Arena::new(2048);
        let old_ptr = a.alloc([1i32, 2, 3]).unwrap().as_mut_ptr();

        let new_ptr = a.realloc(old_ptr, 3, 6).unwrap();
        let v = unsafe { std::slice::from_raw_parts(new_ptr, 3) };
        assert_eq!(v, &[1, 2, 3]);
    }
}
