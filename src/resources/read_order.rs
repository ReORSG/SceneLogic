use crate::asset::dictionary_path_key;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Orders concurrently runnable physical reads using the declared file plan.
/// Paths are already validated, relative to the asset root. Browser locks and
/// cancellation stay with the caller.
pub struct FileReadOrder {
    declared: BTreeMap<String, (usize, bool)>,
    required_bindings: BTreeSet<String>,
}

impl FileReadOrder {
    pub fn new<'a>(
        declared: impl IntoIterator<Item = (&'a str, bool)>,
        required_bindings: impl IntoIterator<Item = &'a str>,
    ) -> Self {
        let mut files = BTreeMap::new();
        for (rank, (path, required)) in declared.into_iter().enumerate() {
            let entry = files
                .entry(dictionary_path_key(path).into_owned())
                .or_insert((rank, required));
            // Dictionary aliases share the first declared rank and strongest priority.
            entry.1 |= required;
        }
        Self {
            declared: files,
            required_bindings: required_bindings.into_iter().map(str::to_owned).collect(),
        }
    }

    pub fn ready_indices(&self, requests: &[(&str, Option<&str>)]) -> Vec<usize> {
        let mut indices: Vec<_> = (0..requests.len()).collect();
        indices.sort_by_cached_key(|&index| {
            let (path, binding) = requests[index];
            let (rank, required) = self
                .declared
                .get(dictionary_path_key(path).as_ref())
                .copied()
                .unwrap_or((usize::MAX, false));
            let required =
                required || binding.is_some_and(|name| self.required_bindings.contains(name));
            (Reverse(required), rank)
        });
        indices
    }
}
