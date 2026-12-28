use crate::List;
use core::fmt;
use core::marker::PhantomData;
use core::ops::{Index, IndexMut};

/// A typed index into a [`Table`].
pub trait Id: Copy + Eq + fmt::Debug {
    fn new(index: usize) -> Self;
    fn index(self) -> usize;
}

/// An array indexed by its own id type, so an index of one table cannot be used on another.
pub struct Table<I, T> {
    items: List<T>,
    id: PhantomData<I>,
}

impl<I: Id, T> Table<I, T> {
    pub const fn new() -> Self {
        Table {
            items: List::new(),
            id: PhantomData,
        }
    }
    pub fn push(&mut self, item: T) -> I {
        let id = self.next_id();
        self.items.push(item);
        id
    }
    /// The id the next pushed item will get.
    pub fn next_id(&self) -> I {
        I::new(self.items.len())
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn get(&self, id: I) -> Option<&T> {
        self.items.get(id.index())
    }
    pub fn get_mut(&mut self, id: I) -> Option<&mut T> {
        self.items.get_mut(id.index())
    }
    pub fn ids(&self) -> impl DoubleEndedIterator<Item = I> + ExactSizeIterator + use<I, T> {
        (0..self.items.len()).map(I::new)
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (I, &T)> + ExactSizeIterator {
        self.items.iter().enumerate().map(|(i, t)| (I::new(i), t))
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (I, &mut T)> {
        self.items
            .iter_mut()
            .enumerate()
            .map(|(i, t)| (I::new(i), t))
    }
    pub fn as_slice(&self) -> &[T] {
        &self.items
    }
    pub fn slice(&self, range: Range<I>) -> &[T] {
        &self.items[range.start as usize..range.end as usize]
    }
    pub fn slice_mut(&mut self, range: Range<I>) -> &mut [T] {
        &mut self.items[range.start as usize..range.end as usize]
    }
    /// Appends the items and returns where they landed.
    pub fn extend(&mut self, items: impl IntoIterator<Item = T>) -> Range<I> {
        let start = self.items.len() as u32;
        self.items.extend(items);
        Range::new(start, self.items.len() as u32)
    }
    pub fn truncate(&mut self, len: usize) {
        self.items.truncate(len);
    }
    pub fn clear(&mut self) {
        self.items.clear();
    }
    pub fn resize(&mut self, len: usize, fill: T)
    where
        T: Clone,
    {
        self.items.resize(len, fill);
    }
    pub fn bytes(&self) -> usize {
        let Table { items, id: _ } = self;
        items.bytes()
    }
}

impl<I: Id, T> Default for Table<I, T> {
    fn default() -> Self {
        Table::new()
    }
}

impl<I, T: Clone> Clone for Table<I, T> {
    fn clone(&self) -> Self {
        Table {
            items: self.items.clone(),
            id: PhantomData,
        }
    }
}

impl<I, T: PartialEq> PartialEq for Table<I, T> {
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

impl<I, T: fmt::Debug> fmt::Debug for Table<I, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.items.fmt(f)
    }
}

impl<I: Id, T> Index<I> for Table<I, T> {
    type Output = T;
    #[inline]
    fn index(&self, id: I) -> &T {
        &self.items[id.index()]
    }
}

impl<I: Id, T> IndexMut<I> for Table<I, T> {
    #[inline]
    fn index_mut(&mut self, id: I) -> &mut T {
        &mut self.items[id.index()]
    }
}

impl<I: Id, T> FromIterator<T> for Table<I, T> {
    fn from_iter<It: IntoIterator<Item = T>>(iter: It) -> Self {
        Table {
            items: List::from_iter(iter),
            id: PhantomData,
        }
    }
}

/// A run of consecutive items of a [`Table`].
pub struct Range<I> {
    pub start: u32,
    pub end: u32,
    id: PhantomData<I>,
}

impl<I> Range<I> {
    pub const EMPTY: Self = Range::new(0, 0);
    pub const fn new(start: u32, end: u32) -> Self {
        Range {
            start,
            end,
            id: PhantomData,
        }
    }
    pub const fn len(self) -> usize {
        (self.end - self.start) as usize
    }
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }
}

impl<I: Id> Range<I> {
    pub fn at(self, i: usize) -> I {
        assert!(i < self.len());
        I::new(self.start as usize + i)
    }
    pub fn first(self) -> Option<I> {
        (!self.is_empty()).then(|| I::new(self.start as usize))
    }
    pub fn iter(self) -> impl DoubleEndedIterator<Item = I> + ExactSizeIterator + use<I> {
        (self.start..self.end).map(|i| I::new(i as usize))
    }
    pub fn contains(self, id: I) -> bool {
        (self.start as usize..self.end as usize).contains(&id.index())
    }
}

impl<I> Clone for Range<I> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<I> Copy for Range<I> {}
impl<I> Default for Range<I> {
    fn default() -> Self {
        Range::EMPTY
    }
}
impl<I> PartialEq for Range<I> {
    fn eq(&self, other: &Self) -> bool {
        (self.start, self.end) == (other.start, other.end)
    }
}
impl<I> Eq for Range<I> {}
impl<I> core::hash::Hash for Range<I> {
    fn hash<H: core::hash::Hasher>(&self, h: &mut H) {
        h.write_u32(self.start);
        h.write_u32(self.end);
    }
}
impl<I> fmt::Debug for Range<I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{}", self.start, self.end)
    }
}
