use std::hash::{BuildHasher, Hash};

use crate::arena::{Arena, ArenaErr};
use crate::arena_vec::Avec;

const GROUP_SIZE: u32 = 15;
const METADATA_WORD_SIZE_BYTES: usize = 16;
const HASH_SIZE_BITS: u32 = 64;
const EMTPY_META_SLOT_TAG: u32 = 0;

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

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn len(&self) -> usize {
        self.len
    }

    fn cap(&self) -> usize {
        self.cap
    }

    fn exceeds_loading_factor(&self) -> bool {
        self.len() >= (0.873 * self.cap() as f64) as usize
    }

    fn round_up_to_pow_2(n: usize) -> usize {
        if n <= 1 {
            1
        } else {
            1usize << (usize::BITS - (n - 1).leading_zeros())
        }
    }

    fn num_groups(&self) -> usize {
        self.cap() / GROUP_SIZE as usize
    }

    fn ofw_bit(&self, hash: u64) -> u8 {
        1u8 << (hash & 7)
    }

    fn tag(&self, hash: u64) -> u8 {
        let t = hash as u8;
        if t < 2 {
            t + 8
        } else {
            t
        }
    }

    fn get_first_group_idx(&self, hash: u64) -> usize {
        if self.num_groups() == 1 {
            0
        } else {
            (hash >> (HASH_SIZE_BITS - self.num_groups().trailing_zeros())) as usize
        }
    }

    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    fn match_bytes(&self, group_meta: &[u8; METADATA_WORD_SIZE_BYTES], byte: u8) -> u16 {
        use std::arch::x86_64::*;
        unsafe {
            let v = _mm_loadu_si128(group_meta.as_ptr().cast::<__m128i>());
            let cmp = _mm_cmpeq_epi8(v, _mm_set1_epi8(byte as i8));
            (_mm_movemask_epi8(cmp) as u16) & 0x7FFF
        }
    }

    #[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
    fn match_bytes(&self, group_meta: &[u8; 16], byte: u8) -> u16 {
        use std::arch::aarch64::*;
        const WEIGHTS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 0];
        unsafe {
            let v = vld1q_u8(group_meta.as_ptr());
            let cmp = vceqq_u8(v, vdupq_n_u8(byte));
            let masked = vandq_u8(cmp, vld1q_u8(WEIGHTS.as_ptr()));
            let lo = vaddv_u8(vget_low_u8(masked)) as u16;
            let hi = vaddv_u8(vget_high_u8(masked)) as u16;
            lo | (hi << 8)
        }
    }

    #[cfg(not(any(
        all(target_arch = "x86_64", target_feature = "sse2"),
        all(target_arch = "aarch64", target_feature = "neon"),
    )))]
    fn match_bytes(&self, group_meta: &[u8; METADATA_WORD_SIZE_BYTES], byte: u8) -> u16 {
        let mut mask = 0u16;
        for (i, meta_byte) in group_meta.iter().enumerate().take(GROUP_SIZE as usize) {
            if meta_byte == &byte {
                mask |= 1 << i;
            }
        }
        mask
    }

    fn get_group_meta_slice(&self, group_idx: usize) -> [u8; METADATA_WORD_SIZE_BYTES] {
        self.metadata_vec
            .as_slice()
            .as_chunks::<{ METADATA_WORD_SIZE_BYTES }>()
            .0[group_idx]
    }

    fn find_ele_in_group(&self, group_idx: usize, match_byte: u16, item: &T) -> Option<usize> {
        let mut bytes = match_byte;
        while bytes != 0 {
            let offset = bytes.trailing_zeros() as usize;
            let ele = self.data_vec[group_idx * GROUP_SIZE as usize + offset];
            if ele == *item {
                return Some(group_idx * GROUP_SIZE as usize + offset);
            }
            bytes &= bytes - 1;
        }
        None
    }

    fn find_element(&self, hash: u64, item: &T) -> Option<usize> {
        let mut group_idx = self.get_first_group_idx(hash);
        let mut step = 0;
        loop {
            let group_metadata_slice: [u8; METADATA_WORD_SIZE_BYTES] =
                self.get_group_meta_slice(group_idx);
            // if group_metadata_slice[15] & self.ofw_bit(hash) == 0 {
            //     return None;
            // }

            let match_mask_u16 = self.match_bytes(&group_metadata_slice, self.tag(hash));
            if let Some(idx) = self.find_ele_in_group(group_idx, match_mask_u16, item) {
                return Some(idx);
            }

            step += 1;
            group_idx = (group_idx + step) & (self.num_groups() - 1);

            if step == self.num_groups() {
                return None;
            }
        }
    }

    pub fn contains(&self, item: &T) -> bool {
        if self.is_empty() {
            return false;
        }

        let hash = self.hasher.hash_one(item);
        self.find_element(hash, item).is_some()
    }

    fn grow_with_cap_of_next_power_of_2(&mut self) -> Result<(), ArenaErr> {
        let new_cap = 1usize << (self.cap().trailing_zeros() + 1);
        self.metadata_vec.grow_with_capacity(new_cap)?;
        self.data_vec.grow_with_capacity(new_cap)?;
        self.cap = new_cap;
        Ok(())
    }

    fn empty_slot_in_group(&self, group_idx: usize) -> Option<usize> {
        let metadata_slice = self.get_group_meta_slice(group_idx);
        let match_mask = self.match_bytes(&metadata_slice, EMTPY_META_SLOT_TAG as u8);
        if match_mask == 0 {
            return None;
        }
        Some(match_mask.trailing_zeros() as usize)
    }

    pub fn insert(&mut self, item: &T) -> Result<(), ArenaErr> {
        if self.contains(item) {
            return Ok(());
        }

        if self.exceeds_loading_factor() {
            self.grow_with_cap_of_next_power_of_2()?;
        }

        let hash = self.hasher.hash_one(item);
        let tag = self.tag(hash);

        let mut group_idx = self.get_first_group_idx(hash);
        let mut step = 0;
        let mut idx = self.empty_slot_in_group(group_idx);
        while idx.is_none() {
            step += 1;
            group_idx = (group_idx + step) & (self.num_groups() - 1);
            idx = self.empty_slot_in_group(group_idx);
        }
        let slot_idx = idx.unwrap();
        let meta_idx = METADATA_WORD_SIZE_BYTES * group_idx + slot_idx;
        let data_idx = GROUP_SIZE as usize * group_idx + slot_idx;
        self.metadata_vec[meta_idx] = tag;
        self.data_vec[data_idx] = *item;
        self.len += 1;
        Ok(())
    }

    fn remove(&mut self, item: &T) {
        let hash = self.hasher.hash_one(item);
        if let Some(idx) = self.find_element(hash, item) {
            let group_idx = if idx == 0 {
                idx
            } else {
                idx / GROUP_SIZE as usize
            };
            let offset = idx % GROUP_SIZE as usize;
            let meta_idx = group_idx * METADATA_WORD_SIZE_BYTES + offset;
            self.metadata_vec[meta_idx] = 0;
            self.len -= 1;
        }
    }
}

pub struct Iter<'b, T> {
    metadata: &'b [u8],
    data: &'b [T],
    group_idx: usize,
    slot_idx: usize,
    remaining: usize,
}

impl<'a, T> AHashSet<'a, T> {
    pub fn iter(&self) -> Iter<'_, T> {
        Iter {
            metadata: self.metadata_vec.as_slice(),
            data: self.data_vec.as_slice(),
            group_idx: 0,
            slot_idx: 0,
            remaining: self.len,
        }
    }
}

impl<'b, T> Iterator for Iter<'b, T> {
    type Item = &'b T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }

        let num_groups = self.metadata.len().div_euclid(METADATA_WORD_SIZE_BYTES);
        while self.group_idx < num_groups {
            let meta_base = self.group_idx * METADATA_WORD_SIZE_BYTES;
            let group_base = self.group_idx * GROUP_SIZE as usize;
            while self.slot_idx < GROUP_SIZE as usize {
                let slot_idx = self.slot_idx;
                self.slot_idx += 1;
                if self.metadata[meta_base + slot_idx] as u32 != EMTPY_META_SLOT_TAG {
                    self.remaining -= 1;
                    return Some(&self.data[group_base + slot_idx]);
                }
            }
            self.slot_idx = 0;
            self.group_idx += 1;
        }

        None
    }
}

impl<'a, 'b, T> IntoIterator for &'b AHashSet<'a, T> {
    type Item = &'b T;
    type IntoIter = Iter<'b, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

pub struct IntoIter<'a, T> {
    metadata: Avec<'a, u8>,
    data: Avec<'a, T>,
    group_idx: usize,
    slot_idx: usize,
    remaining: usize,
}

impl<'a, T: Copy> IntoIterator for AHashSet<'a, T> {
    type Item = T;
    type IntoIter = IntoIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        IntoIter {
            metadata: self.metadata_vec,
            data: self.data_vec,
            group_idx: 0,
            slot_idx: 0,
            remaining: self.len,
        }
    }
}

impl<'a, T: Copy> Iterator for IntoIter<'a, T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }

        let num_groups = self.metadata.len().div_euclid(METADATA_WORD_SIZE_BYTES);
        while self.group_idx < num_groups as usize {
            let meta_base = self.group_idx * METADATA_WORD_SIZE_BYTES as usize;
            let group_base = self.group_idx * GROUP_SIZE as usize;
            while self.slot_idx < GROUP_SIZE as usize {
                let slot_idx = self.slot_idx;
                self.slot_idx += 1;

                if self.metadata[meta_base + slot_idx] as u32 != EMTPY_META_SLOT_TAG {
                    self.remaining -= 1;
                    return Some(self.data[group_base + slot_idx]);
                }
            }
            self.group_idx += 1;
            self.slot_idx = 0;
        }

        None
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

    #[test]
    fn get_group_meta_slice() {
        let arena = Arena::new(1024);
        let mut hm = AHashSet::<i32>::with_capacity(&arena, 32).unwrap();
        let group_idx = 1;
        let meta_slice = [1u8; METADATA_WORD_SIZE_BYTES];
        let start_idx = group_idx * METADATA_WORD_SIZE_BYTES;
        for i in start_idx..start_idx + METADATA_WORD_SIZE_BYTES {
            hm.metadata_vec[i] = 1u8;
        }
        assert_eq!(hm.get_group_meta_slice(1), meta_slice);
    }

    #[test]
    fn find_ele_in_group() {
        let arena = Arena::new(1024);
        let mut hm = AHashSet::<i32>::with_capacity(&arena, 32).unwrap();

        let group_idx = 0usize;
        let ele = 3;
        let (mut match_byte, mut offset_as_in_match_byte): (u16, usize) = (2u16, 1);
        assert_eq!(hm.find_ele_in_group(group_idx, match_byte, &ele), None);

        let mut ele_data_idx = group_idx * GROUP_SIZE as usize + offset_as_in_match_byte;
        hm.data_vec[ele_data_idx] = ele;
        assert_eq!(
            hm.find_ele_in_group(group_idx, match_byte, &ele),
            Some(ele_data_idx)
        );

        match_byte = 3;
        offset_as_in_match_byte = 0;
        ele_data_idx = group_idx * GROUP_SIZE as usize + offset_as_in_match_byte;
        hm.data_vec[ele_data_idx] = ele;
        assert_eq!(
            hm.find_ele_in_group(group_idx, match_byte, &ele),
            Some(ele_data_idx)
        );
    }

    fn place(
        hm: &mut AHashSet<'_, i32>,
        group_idx: usize,
        slot: usize,
        tag: u8,
        val: i32,
    ) -> usize {
        let meta_idx = METADATA_WORD_SIZE_BYTES * group_idx + slot;
        let data_idx = GROUP_SIZE as usize * group_idx + slot;
        hm.metadata_vec[meta_idx] = tag;
        hm.data_vec[data_idx] = val;
        hm.len += 1;
        data_idx
    }

    #[test]
    fn find_element() {
        let arena = Arena::new(1024);
        let mut hm = AHashSet::<i32>::with_capacity(&arena, 32).unwrap();

        assert!(hm.find_element(0, &2).is_none());

        let item = 2;
        let hash = hm.hasher.hash_one(2);
        let group_idx = hm.get_first_group_idx(hash);
        let tag = hm.tag(hash);
        let empty_slot_idx = 3;
        let data_idx = place(&mut hm, group_idx, empty_slot_idx, tag, item);
        assert_eq!(hm.find_element(hash, &item), Some(data_idx));

        // Same-group tag collision
        let mut hm = AHashSet::<i32>::with_capacity(&arena, 4 * GROUP_SIZE as usize).unwrap();
        let shift = HASH_SIZE_BITS - hm.num_groups().trailing_zeros();
        let const_start_group = 2usize;
        let hash_from_const_start_group = ((const_start_group as u64) << shift) | 0x2Au64;
        let tag = hm.tag(hash_from_const_start_group);

        place(&mut hm, const_start_group, 0, tag, 100);
        place(&mut hm, const_start_group, 2, tag, 101);
        let same_group_idx = place(&mut hm, const_start_group, 5, tag, 42);
        assert_eq!(
            hm.find_element(hash_from_const_start_group, &42),
            Some(same_group_idx)
        );

        // Multi-step probe hits (2 -> 3 -> 1 -> 0)
        let step1_data_idx = place(&mut hm, 3, 4, tag, 201);
        assert_eq!(
            hm.find_element(hash_from_const_start_group, &201),
            Some(step1_data_idx)
        );

        let step2_data_idx = place(&mut hm, 1, 7, tag, 202);
        assert_eq!(
            hm.find_element(hash_from_const_start_group, &202),
            Some(step2_data_idx)
        );

        let step3_data_idx = place(&mut hm, 0, 14, tag, 203);
        assert_eq!(
            hm.find_element(hash_from_const_start_group, &203),
            Some(step3_data_idx)
        );
    }

    #[test]
    fn empty_slot_in_group() {
        let arena = Arena::new(1024);
        let mut hm = AHashSet::<i32>::with_capacity(&arena, 32).unwrap();
        let tag = 23;
        let val = 3;
        let group_idx = 0;
        let slot = 1;
        place(&mut hm, group_idx, slot, tag, val);
        assert_eq!(hm.empty_slot_in_group(0), Some(0));

        let group_idx = 1;
        for slot in 0..GROUP_SIZE {
            place(&mut hm, group_idx, slot as usize, tag, slot as i32);
        }
        assert_eq!(hm.empty_slot_in_group(1), None);
    }

    #[test]
    fn grow_with_cap_of_next_power_of_2() {
        let arena = Arena::new(1024);
        let mut hm = AHashSet::<i32>::with_capacity(&arena, 32).unwrap();
        let old_cap = hm.cap();
        let new_cap = 1usize << (old_cap.trailing_zeros() + 1);
        let res = hm.grow_with_cap_of_next_power_of_2();
        assert_eq!(res, Ok(()));
        assert_eq!(hm.cap(), new_cap);
        assert_eq!(hm.metadata_vec.cap(), new_cap);
        assert_eq!(hm.data_vec.cap(), new_cap);

        let res = hm.grow_with_cap_of_next_power_of_2();
        assert!(res.is_err());
    }

    #[test]
    fn insert() {
        let arena = Arena::new(1024);
        let mut hm = AHashSet::<i32>::with_capacity(&arena, 32).unwrap();
        assert!(hm.insert(&1).is_ok());
        assert!(hm.contains(&1));
    }

    #[test]
    fn remove() {
        let arena = Arena::new(1024);
        let mut hm = AHashSet::<i32>::with_capacity(&arena, 32).unwrap();
        assert!(hm.insert(&1).is_ok());
        assert!(hm.contains(&1));
        let len = hm.len();
        hm.remove(&1);
        assert!(!hm.contains(&1));
        assert_eq!(hm.len(), len - 1);
    }

    #[test]
    fn iter() {
        let arena = Arena::new(1024);
        let mut hm = AHashSet::<i32>::with_capacity(&arena, 32).unwrap();
        assert_eq!(hm.iter().next(), None);
        assert_eq!((&hm).into_iter().next(), None);

        for i in 0..16 {
            hm.insert(&i).unwrap();
        }
        hm.remove(&3);
        hm.remove(&12);

        let expected: Vec<i32> = (0..16).filter(|&x| x != 3 && x != 12).collect();

        let mut iter = hm.iter();
        let mut from_iter: Vec<i32> = (&mut iter).copied().collect();
        assert_eq!(iter.next(), None);
        from_iter.sort_unstable();
        assert_eq!(from_iter, expected);

        let mut from_ref_into_iter: Vec<i32> = Vec::new();
        for &val in &hm {
            from_ref_into_iter.push(val);
        }
        from_ref_into_iter.sort_unstable();
        assert_eq!(from_ref_into_iter, expected);
        assert_eq!(hm.len(), expected.len());
    }

    #[test]
    fn into_inter() {
        let arena = Arena::new(2048);
        let empty = AHashSet::<i32>::with_capacity(&arena, 32).unwrap();
        assert_eq!(empty.into_iter().next(), None);

        let mut hm = AHashSet::<i32>::with_capacity(&arena, 32).unwrap();
        for i in 0..16 {
            hm.insert(&i).unwrap();
        }
        hm.remove(&3);
        hm.remove(&12);

        let expected: Vec<i32> = (0..16).filter(|&x| x != 3 && x != 12).collect();

        let mut into_iter = hm.into_iter();
        let mut collected: Vec<i32> = (&mut into_iter).collect();
        assert_eq!(into_iter.next(), None);
        collected.sort_unstable();
        assert_eq!(collected, expected);
    }
}
