//! Short lists of values keyed by vertex, chained through one flat array.

/// Marks the end of a chain.
const END: u32 = u32::MAX;

/// A vertex rarely holds more than a few entries, and a separate allocation per vertex costs more
/// than searching its short chain. Entries of a vertex are visited newest first.
pub(crate) struct VertexLists<T> {
    head: Vec<u32>,
    entries: Vec<(T, u32)>,
}

impl<T> VertexLists<T> {
    /// Room for `expected_entries` before the entry array must grow (and copy itself).
    pub fn new(vertex_count: usize, expected_entries: usize) -> Self {
        Self { head: vec![END; vertex_count], entries: Vec::with_capacity(expected_entries) }
    }

    /// Adds `value` to the vertex's list and returns its entry index.
    pub fn push(&mut self, vertex: u32, value: T) -> usize {
        let index = self.entries.len();
        let head = &mut self.head[vertex as usize];
        self.entries.push((value, *head));
        *head = u32::try_from(index).expect("fewer than u32::MAX vertex list entries");
        index
    }

    /// The vertex's entries as `(entry index, value)`, newest first.
    pub fn of(&self, vertex: u32) -> impl Iterator<Item = (usize, &T)> {
        let mut next = self.head[vertex as usize];
        std::iter::from_fn(move || {
            let index = (next != END).then_some(next as usize)?;
            let (value, following) = &self.entries[index];
            next = *following;
            Some((index, value))
        })
    }

    pub fn get_mut(&mut self, entry: usize) -> &mut T {
        &mut self.entries[entry].0
    }

    pub fn vertex_count(&self) -> usize {
        self.head.len()
    }
}
