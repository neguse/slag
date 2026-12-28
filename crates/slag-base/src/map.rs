use crate::List;
use core::borrow::Borrow;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::ops::Index;

/// Multiply-and-rotate hashing with fixed constants.
///
/// The hash is the same in every run and on every machine width that matters here.
/// It is not meant to resist chosen keys: the work limit of a request bounds what an attacker can cost.
#[derive(Default, Clone, Copy)]
pub struct FixedHasher(u64);

const K: u64 = 0x9E37_79B9_7F4A_7C15;

impl FixedHasher {
    #[inline]
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(26) ^ word).wrapping_mul(K);
    }
}

impl Hasher for FixedHasher {
    #[inline]
    fn finish(&self) -> u64 {
        let h = self.0;
        h ^ (h >> 32)
    }
    fn write(&mut self, bytes: &[u8]) {
        let (chunks, rest) = bytes.as_chunks::<8>();
        for c in chunks {
            self.add(u64::from_le_bytes(*c));
        }
        if !rest.is_empty() {
            let mut last = [0u8; 8];
            last[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(last) ^ ((rest.len() as u64) << 56));
        }
    }
    #[inline]
    fn write_u8(&mut self, n: u8) {
        self.add(n as u64);
    }
    #[inline]
    fn write_u16(&mut self, n: u16) {
        self.add(n as u64);
    }
    #[inline]
    fn write_u32(&mut self, n: u32) {
        self.add(n as u64);
    }
    #[inline]
    fn write_u64(&mut self, n: u64) {
        self.add(n);
    }
    #[inline]
    fn write_usize(&mut self, n: usize) {
        self.add(n as u64);
    }
}

pub fn hash_of<T: Hash + ?Sized>(value: &T) -> u32 {
    let mut h = FixedHasher::default();
    value.hash(&mut h);
    h.finish() as u32
}

const FREE: u32 = u32::MAX;

/// A hash map that iterates in insertion order.
///
/// Output must not depend on hashing, so the order in which keys were added is the only order it exposes.
#[derive(Clone)]
pub struct Map<K, V> {
    entries: List<(K, V)>,
    slots: List<u32>,
}

impl<K, V> Map<K, V> {
    pub const fn new() -> Self {
        Map {
            entries: List::new(),
            slots: List::new(),
        }
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&K, &V)> + ExactSizeIterator {
        self.entries.iter().map(|(k, v)| (k, v))
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&K, &mut V)> {
        self.entries.iter_mut().map(|(k, v)| (&*k, v))
    }
    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &K> + ExactSizeIterator {
        self.entries.iter().map(|(k, _)| k)
    }
    pub fn values(&self) -> impl DoubleEndedIterator<Item = &V> + ExactSizeIterator {
        self.entries.iter().map(|(_, v)| v)
    }
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.entries.iter_mut().map(|(_, v)| v)
    }
    /// The entry added as number `index`.
    pub fn entry_at(&self, index: usize) -> (&K, &V) {
        let (k, v) = &self.entries[index];
        (k, v)
    }
    pub fn value_at_mut(&mut self, index: usize) -> &mut V {
        &mut self.entries[index].1
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.slots.clear();
    }
    pub fn bytes(&self) -> usize {
        let Map { entries, slots } = self;
        entries.bytes() + slots.bytes()
    }
}

impl<K: Hash + Eq, V> Map<K, V> {
    fn find<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> Result<usize, usize>
    where
        K: Borrow<Q>,
    {
        let mask = self.slots.len().wrapping_sub(1);
        if self.slots.is_empty() {
            return Err(0);
        }
        let mut at = hash_of(key) as usize & mask;
        loop {
            let e = self.slots[at];
            if e == FREE {
                return Err(at);
            }
            if self.entries[e as usize].0.borrow() == key {
                return Ok(e as usize);
            }
            at = (at + 1) & mask;
        }
    }
    fn grow(&mut self) {
        let size = (self.slots.len() * 2).max(8);
        self.slots.clear();
        self.slots.resize(size, FREE);
        for i in 0..self.entries.len() {
            let mut at = hash_of(&self.entries[i].0) as usize & (size - 1);
            while self.slots[at] != FREE {
                at = (at + 1) & (size - 1);
            }
            self.slots[at] = i as u32;
        }
    }
    /// The position of the key in insertion order.
    pub fn index_of<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> Option<usize>
    where
        K: Borrow<Q>,
    {
        self.find(key).ok()
    }
    pub fn get<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        self.find(key).ok().map(|i| &self.entries[i].1)
    }
    pub fn get_mut<Q: Hash + Eq + ?Sized>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        self.find(key).ok().map(|i| &mut self.entries[i].1)
    }
    pub fn contains_key<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.find(key).is_ok()
    }
    /// Adds the entry, or replaces the value of an existing key and returns the old value.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        let (i, new) = self.insert_with(key, || value);
        if let Err(value) = new {
            return Some(core::mem::replace(&mut self.entries[i].1, value()));
        }
        None
    }
    /// Finds the key or adds it. Gives back the closure when the key was already there.
    fn insert_with<F: FnOnce() -> V>(&mut self, key: K, value: F) -> (usize, Result<(), F>) {
        match self.find(&key) {
            Ok(i) => (i, Err(value)),
            Err(mut at) => {
                if (self.entries.len() + 1) * 4 > self.slots.len() * 3 {
                    self.grow();
                    at = self.find(&key).err().unwrap_or(0);
                }
                let i = self.entries.len();
                self.slots[at] = i as u32;
                self.entries.push((key, value()));
                (i, Ok(()))
            }
        }
    }
    pub fn get_or_insert_with(&mut self, key: K, value: impl FnOnce() -> V) -> &mut V {
        let (i, _) = self.insert_with(key, value);
        &mut self.entries[i].1
    }
    /// The position of the key, adding it when it is missing.
    pub fn intern_with(&mut self, key: K, value: impl FnOnce() -> V) -> usize {
        self.insert_with(key, value).0
    }
}

impl<K, V> Default for Map<K, V> {
    fn default() -> Self {
        Map::new()
    }
}

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for Map<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

impl<K: Hash + Eq + Borrow<Q>, Q: Hash + Eq + ?Sized, V> Index<&Q> for Map<K, V> {
    type Output = V;
    fn index(&self, key: &Q) -> &V {
        self.get(key).expect("key is present")
    }
}

impl<K: Hash + Eq, V> FromIterator<(K, V)> for Map<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        let mut m = Map::new();
        for (k, v) in iter {
            m.insert(k, v);
        }
        m
    }
}

/// A hash set that iterates in insertion order.
#[derive(Clone)]
pub struct Set<K>(Map<K, ()>);

impl<K> Set<K> {
    pub const fn new() -> Self {
        Set(Map::new())
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &K> + ExactSizeIterator {
        self.0.keys()
    }
    pub fn at(&self, index: usize) -> &K {
        self.0.entry_at(index).0
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn bytes(&self) -> usize {
        self.0.bytes()
    }
}

impl<K: Hash + Eq> Set<K> {
    /// Adds the key and says whether it was new.
    pub fn insert(&mut self, key: K) -> bool {
        self.0.insert_with(key, || ()).1.is_ok()
    }
    /// Adds the key if it is missing and gives its position.
    pub fn intern(&mut self, key: K) -> usize {
        self.0.intern_with(key, || ())
    }
    /// Adds the key at the end even if it is there already. Searches find the first one.
    pub fn push(&mut self, key: K)
    where
        K: Clone,
    {
        if self.insert(key.clone()) {
            return;
        }
        // The search needs a free slot to end, also when all entries get one.
        if (self.0.entries.len() + 1) * 4 > self.0.slots.len() * 3 {
            self.0.grow();
        }
        self.0.entries.push((key, ()));
    }
    pub fn contains<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.0.contains_key(key)
    }
    pub fn index_of<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> Option<usize>
    where
        K: Borrow<Q>,
    {
        self.0.index_of(key)
    }
}

impl<K> Default for Set<K> {
    fn default() -> Self {
        Set::new()
    }
}

impl<K: fmt::Debug> fmt::Debug for Set<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

impl<K: Hash + Eq> FromIterator<K> for Set<K> {
    fn from_iter<I: IntoIterator<Item = K>>(iter: I) -> Self {
        let mut s = Set::new();
        for k in iter {
            s.insert(k);
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_insertion_order_across_growth() {
        let mut m = Map::new();
        for i in 0..1000u32 {
            assert_eq!(m.insert(i.wrapping_mul(0x9E37_79B1), i), None);
        }
        assert!(m.values().copied().eq(0..1000));
        assert_eq!(m.insert(0, 7), Some(0));
        assert_eq!(m.len(), 1000);
        assert_eq!(m.get(&5u32.wrapping_mul(0x9E37_79B1)), Some(&5));
        assert_eq!(m.get(&12345), None);
    }

    #[test]
    fn a_key_can_have_two_positions() {
        let mut s = Set::new();
        for k in 0..100u32 {
            s.push(k % 7);
        }
        assert!(s.iter().copied().eq((0..100).map(|k| k % 7)));
        assert_eq!(s.index_of(&6), Some(6));
        assert_eq!(s.intern(7), 100);
        assert_eq!(s.intern(3), 3);
    }

    #[test]
    fn set_reports_new_keys() {
        let mut s = Set::new();
        assert!(s.insert("a"));
        assert!(!s.insert("a"));
        assert_eq!(s.intern("b"), 1);
        assert_eq!(s.intern("a"), 0);
    }
}
