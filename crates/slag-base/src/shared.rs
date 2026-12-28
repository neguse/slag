use alloc::sync::Arc;
use core::fmt;
use core::ops::Deref;

/// A value that several owners read, such as the syntax tree of a module while the session changes.
pub struct Shared<T>(Arc<T>);

impl<T> Shared<T> {
    pub fn new(value: T) -> Self {
        Shared(Arc::new(value))
    }
    /// The part of its bytes that this owner has to count. `inside` tells how many the value owns besides itself.
    ///
    /// It has the name that counts everywhere else, so nobody can count the whole value for each of its owners.
    pub fn bytes(&self, inside: impl FnOnce(&T) -> usize) -> usize {
        // The numbers of the owners stand before the value.
        let all = 2 * size_of::<usize>() + size_of::<T>() + inside(&self.0);
        all / Arc::strong_count(&self.0)
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Shared(Arc::clone(&self.0))
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Default> Default for Shared<T> {
    fn default() -> Self {
        Shared::new(T::default())
    }
}

impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        *self.0 == *other.0
    }
}

impl<T: fmt::Debug> fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
