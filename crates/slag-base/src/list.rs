use alloc::vec::Vec;
use core::fmt;
use core::ops::{Deref, DerefMut};

/// A growable array that can report how many bytes it holds.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct List<T>(Vec<T>);

impl<T> List<T> {
    pub const fn new() -> Self {
        List(Vec::new())
    }
    pub fn with_capacity(n: usize) -> Self {
        List(Vec::with_capacity(n))
    }
    pub fn push(&mut self, item: T) {
        self.0.push(item);
    }
    pub fn pop(&mut self) -> Option<T> {
        self.0.pop()
    }
    pub fn insert(&mut self, at: usize, item: T) {
        self.0.insert(at, item);
    }
    pub fn remove(&mut self, at: usize) -> T {
        self.0.remove(at)
    }
    pub fn swap_remove(&mut self, at: usize) -> T {
        self.0.swap_remove(at)
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn truncate(&mut self, len: usize) {
        self.0.truncate(len);
    }
    pub fn reserve(&mut self, extra: usize) {
        self.0.reserve(extra);
    }
    pub fn retain(&mut self, keep: impl FnMut(&T) -> bool) {
        self.0.retain(keep);
    }
    pub fn dedup(&mut self)
    where
        T: PartialEq,
    {
        self.0.dedup();
    }
    pub fn append(&mut self, other: &mut List<T>) {
        self.0.append(&mut other.0);
    }
    pub fn split_off(&mut self, at: usize) -> List<T> {
        List(self.0.split_off(at))
    }
    pub fn resize(&mut self, len: usize, fill: T)
    where
        T: Clone,
    {
        self.0.resize(len, fill);
    }
    pub fn extend_from_slice(&mut self, items: &[T])
    where
        T: Clone,
    {
        self.0.extend_from_slice(items);
    }
    /// Bytes reserved for the elements, without what the elements themselves own.
    pub fn bytes(&self) -> usize {
        self.0.capacity() * size_of::<T>()
    }
    pub fn into_vec(self) -> Vec<T> {
        self.0
    }
}

/// What the lists hold that are elements of something else.
pub fn bytes_in<'a, T: 'a>(lists: impl IntoIterator<Item = &'a List<T>>) -> usize {
    lists.into_iter().map(List::bytes).sum()
}

impl<T> Default for List<T> {
    fn default() -> Self {
        List::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for List<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl<T> Deref for List<T> {
    type Target = [T];
    #[inline]
    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<T> DerefMut for List<T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.0
    }
}

impl<T, const N: usize> From<[T; N]> for List<T> {
    fn from(items: [T; N]) -> Self {
        List(Vec::from(items))
    }
}

impl<T: Clone> From<&[T]> for List<T> {
    fn from(items: &[T]) -> Self {
        List(Vec::from(items))
    }
}

impl<T> From<Vec<T>> for List<T> {
    fn from(items: Vec<T>) -> Self {
        List(items)
    }
}

impl<T> FromIterator<T> for List<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        List(Vec::from_iter(iter))
    }
}

impl<T> Extend<T> for List<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        self.0.extend(iter);
    }
}

impl<T> IntoIterator for List<T> {
    type Item = T;
    type IntoIter = alloc::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a List<T> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut List<T> {
    type Item = &'a mut T;
    type IntoIter = core::slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}
