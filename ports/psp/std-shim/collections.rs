//! `alloc`'s collections, and ordered maps under the hashed names: the hashed ones want a
//! seeded hasher. A crate here needs `Ord` of a key where the desktop needs `Hash`.

#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc::collections::btree_map as hash_map;
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc::collections::btree_set as hash_set;
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc::collections::*;

macro_rules! hashed {
    ($name:ident<$($p:ident),+> on $tree:ident of $item:ty) => {
        /// The ordered collection under the hashed one's name.
        #[stable(feature = "rust1", since = "1.0.0")]
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name<$($p),+>(alloc::collections::$tree<$($p),+>);

        impl<$($p),+> $name<$($p),+> {
            /// An empty one.
            #[stable(feature = "rust1", since = "1.0.0")]
            #[rustc_const_stable(feature = "rust1", since = "1.0.0")]
            pub const fn new() -> Self {
                Self(alloc::collections::$tree::new())
            }

            /// An empty one; a tree reserves nothing.
            #[stable(feature = "rust1", since = "1.0.0")]
            pub fn with_capacity(_: usize) -> Self {
                Self::new()
            }
        }

        #[stable(feature = "rust1", since = "1.0.0")]
        impl<$($p),+> Default for $name<$($p),+> {
            fn default() -> Self {
                Self::new()
            }
        }

        #[stable(feature = "rust1", since = "1.0.0")]
        impl<$($p),+> core::ops::Deref for $name<$($p),+> {
            type Target = alloc::collections::$tree<$($p),+>;
            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }

        #[stable(feature = "rust1", since = "1.0.0")]
        impl<$($p),+> core::ops::DerefMut for $name<$($p),+> {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.0
            }
        }

        #[stable(feature = "rust1", since = "1.0.0")]
        impl<$($p),+> IntoIterator for $name<$($p),+> {
            type Item = $item;
            type IntoIter = <alloc::collections::$tree<$($p),+> as IntoIterator>::IntoIter;
            fn into_iter(self) -> Self::IntoIter {
                self.0.into_iter()
            }
        }

        #[stable(feature = "rust1", since = "1.0.0")]
        impl<'a, $($p),+> IntoIterator for &'a $name<$($p),+> {
            type Item = <&'a alloc::collections::$tree<$($p),+> as IntoIterator>::Item;
            type IntoIter = <&'a alloc::collections::$tree<$($p),+> as IntoIterator>::IntoIter;
            fn into_iter(self) -> Self::IntoIter {
                self.0.iter()
            }
        }
    };
}

hashed!(HashMap<K, V> on BTreeMap of (K, V));
hashed!(HashSet<T> on BTreeSet of T);

#[stable(feature = "rust1", since = "1.0.0")]
impl<K: Ord, V> FromIterator<(K, V)> for HashMap<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(items: I) -> Self {
        Self(items.into_iter().collect())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Ord> FromIterator<T> for HashSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        Self(items.into_iter().collect())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<K: Ord, V> Extend<(K, V)> for HashMap<K, V> {
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, items: I) {
        self.0.extend(items);
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Ord> Extend<T> for HashSet<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, items: I) {
        self.0.extend(items);
    }
}
