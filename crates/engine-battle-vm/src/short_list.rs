//! A list with a small fixed bound, held inline.
//!
//! The battle draw kernels answer a few steps or ghosts per body, and several
//! passes ask them again each frame; a heap list per answer was a good part of
//! a battle frame's allocations.

/// Up to `N` values in order, read as a slice.
#[derive(Clone, Copy)]
pub struct ShortList<T, const N: usize> {
    items: [T; N],
    len: usize,
}

impl<T: Copy + Default, const N: usize> Default for ShortList<T, N> {
    fn default() -> Self {
        Self {
            items: [T::default(); N],
            len: 0,
        }
    }
}

impl<T, const N: usize> ShortList<T, N> {
    /// Append `item`. Panics past `N`.
    pub fn push(&mut self, item: T) {
        self.items[self.len] = item;
        self.len += 1;
    }
}

impl<T, const N: usize> std::ops::Deref for ShortList<T, N> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.items[..self.len]
    }
}

impl<T, const N: usize> IntoIterator for ShortList<T, N> {
    type Item = T;
    type IntoIter = std::iter::Take<std::array::IntoIter<T, N>>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter().take(self.len)
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a ShortList<T, N> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<T: PartialEq, const N: usize> PartialEq for ShortList<T, N> {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl<T: Eq, const N: usize> Eq for ShortList<T, N> {}

impl<T: std::fmt::Debug, const N: usize> std::fmt::Debug for ShortList<T, N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.iter().fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::ShortList;

    #[test]
    fn reads_and_compares_only_what_was_pushed() {
        let mut a: ShortList<u8, 3> = ShortList::default();
        assert!(a.is_empty());
        a.push(7);
        a.push(0);
        assert_eq!(*a, [7, 0]);
        assert_eq!(a.into_iter().collect::<Vec<_>>(), [7, 0]);
        let mut b = ShortList::default();
        b.push(7);
        assert_ne!(a, b);
    }
}
