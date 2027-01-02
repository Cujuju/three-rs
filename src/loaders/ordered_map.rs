//! A `Map` with string keys, for the loaders whose output follows its order.

use std::collections::HashMap;

#[derive(Clone, Debug)]
pub(super) struct OrderedMap<T> {
    entries: Vec<(String, T)>,
    positions: HashMap<String, usize>,
}

impl<T> Default for OrderedMap<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            positions: HashMap::new(),
        }
    }
}

impl<T> OrderedMap<T> {
    /// `map.set( key, value )`. A key set again keeps its place.
    pub fn set(&mut self, key: impl Into<String>, value: T) {
        let key = key.into();
        if let Some(&i) = self.positions.get(&key) {
            self.entries[i].1 = value;
        } else {
            self.positions.insert(key.clone(), self.entries.len());
            self.entries.push((key, value));
        }
    }

    /// `map.get( key )`.
    pub fn get(&self, key: &str) -> Option<&T> {
        self.positions.get(key).map(|&i| &self.entries[i].1)
    }

    /// `map.get( key )`, set to the default first if there is none.
    pub fn or_default(&mut self, key: &str) -> &mut T
    where
        T: Default,
    {
        if !self.positions.contains_key(key) {
            self.set(key, T::default());
        }
        &mut self.entries[self.positions[key]].1
    }

    /// The entries as they were added.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &T)> {
        self.entries
            .iter()
            .map(|(key, value)| (key.as_str(), value))
    }
}
