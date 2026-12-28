//! A JavaScript object used as a map, for the loaders whose output follows the
//! order `for ( const key in object )` meets its keys in.

use std::collections::HashMap;

use super::js_text::array_index;

#[derive(Clone, Debug)]
pub(super) struct JsObject<T> {
    entries: Vec<(String, T)>,
    positions: HashMap<String, usize>,
}

impl<T> Default for JsObject<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            positions: HashMap::new(),
        }
    }
}

impl<T> JsObject<T> {
    /// `object[ key ] = value`. A key set again keeps its place.
    pub fn set(&mut self, key: impl Into<String>, value: T) {
        let key = key.into();
        if let Some(&i) = self.positions.get(&key) {
            self.entries[i].1 = value;
        } else {
            self.positions.insert(key.clone(), self.entries.len());
            self.entries.push((key, value));
        }
    }

    /// `object[ key ]`.
    pub fn get(&self, key: &str) -> Option<&T> {
        self.positions.get(key).map(|&i| &self.entries[i].1)
    }

    /// `object[ key ]`, to change it.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut T> {
        self.positions.get(key).map(|&i| &mut self.entries[i].1)
    }

    /// `object[ key ]`, set to the default first if there is none.
    pub fn or_default(&mut self, key: &str) -> &mut T
    where
        T: Default,
    {
        if self.get(key).is_none() {
            self.set(key, T::default());
        }
        self.get_mut(key).expect("just set")
    }

    /// Array indices ascending, then the rest as they were added.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &T)> {
        let mut entries: Vec<_> = self.entries.iter().collect();
        entries.sort_by_key(|(key, _)| array_index(key).unwrap_or(u32::MAX));
        entries
            .into_iter()
            .map(|(key, value)| (key.as_str(), value))
    }
}

/// As they were added.
impl<T> IntoIterator for JsObject<T> {
    type Item = (String, T);
    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_met_in_javascripts_order() {
        let mut object = JsObject::default();
        for key in ["b", "10", "a", "2", "02", "4294967295", "b"] {
            object.set(key, ());
        }
        let order: Vec<_> = object.iter().map(|(key, _)| key).collect();
        assert_eq!(order, ["2", "10", "b", "a", "02", "4294967295"]);
    }
}
