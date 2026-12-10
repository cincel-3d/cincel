//! Half-edges around each vertex: for every corner of every triangle, the vertex after it and
//! the vertex before it, grouped by the corner's vertex in triangle order.

pub(crate) const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Default)]
pub(crate) struct Edge {
    pub next: u32,
    pub prev: u32,
}

pub(crate) struct Adjacency {
    /// Edges of vertex `v` are `edges[offsets[v]..offsets[v + 1]]`.
    offsets: Vec<u32>,
    edges: Vec<Edge>,
}

impl Adjacency {
    pub fn new(vertex_count: usize, index_count: usize) -> Self {
        Self { offsets: vec![0; vertex_count + 1], edges: vec![Edge::default(); index_count] }
    }

    /// Rebuilds the table for `indices`, on welded vertices when `remap` is given.
    pub fn update(&mut self, indices: &[u32], remap: Option<&[u32]>) {
        let weld = |vertex: u32| remap.map_or(vertex, |remap| remap[vertex as usize]);
        // offsets[1 + v] counts, then becomes v's start, then advances to v's end (= next start).
        let starts = &mut self.offsets[1..];
        starts.fill(0);
        for &index in indices {
            starts[weld(index) as usize] += 1;
        }
        let mut offset = 0;
        for slot in starts.iter_mut() {
            let count = *slot;
            *slot = offset;
            offset += count;
        }
        for triangle in indices.as_chunks::<3>().0 {
            let [a, b, c] = [weld(triangle[0]), weld(triangle[1]), weld(triangle[2])];
            for (vertex, next, prev) in [(a, b, c), (b, c, a), (c, a, b)] {
                let slot = &mut starts[vertex as usize];
                self.edges[*slot as usize] = Edge { next, prev };
                *slot += 1;
            }
        }
        self.offsets[0] = 0;
    }

    pub fn edges_of(&self, vertex: u32) -> &[Edge] {
        let vertex = vertex as usize;
        &self.edges[self.offsets[vertex] as usize..self.offsets[vertex + 1] as usize]
    }

    pub fn edge_count(&self, vertex: usize) -> usize {
        (self.offsets[vertex + 1] - self.offsets[vertex]) as usize
    }

    pub fn has_edge(&self, from: u32, to: u32) -> bool {
        self.edges_of(from).iter().any(|edge| edge.next == to)
    }
}
