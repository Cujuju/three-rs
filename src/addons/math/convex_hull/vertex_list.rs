//! `VertexNode` and `VertexList` of `ConvexHull.js`: a doubly linked list
//! whose links are indices into one node array.

/// `VertexNode`, less its point, which stays in the hull's vertex array.
#[derive(Clone, Copy, Default)]
pub(super) struct VertexNode {
    pub prev: Option<usize>,
    pub next: Option<usize>,
    /// The face this vertex can see.
    pub face: Option<usize>,
}

/// `VertexList`.
#[derive(Default)]
pub(super) struct VertexList {
    head: Option<usize>,
    tail: Option<usize>,
}

impl VertexList {
    pub fn first(&self) -> Option<usize> {
        self.head
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn insert_before(&mut self, nodes: &mut [VertexNode], target: usize, vertex: usize) {
        let prev = nodes[target].prev;
        nodes[vertex].prev = prev;
        nodes[vertex].next = Some(target);
        match prev {
            Some(prev) => nodes[prev].next = Some(vertex),
            None => self.head = Some(vertex),
        }
        nodes[target].prev = Some(vertex);
    }

    pub fn append(&mut self, nodes: &mut [VertexNode], vertex: usize) {
        nodes[vertex].next = None;
        self.append_chain(nodes, vertex);
    }

    /// Appends `vertex` and everything linked after it.
    pub fn append_chain(&mut self, nodes: &mut [VertexNode], vertex: usize) {
        match self.tail {
            Some(tail) => nodes[tail].next = Some(vertex),
            None => self.head = Some(vertex),
        }
        nodes[vertex].prev = self.tail;

        let mut last = vertex;
        while let Some(next) = nodes[last].next {
            last = next;
        }
        self.tail = Some(last);
    }

    /// Unlinks `start..=end`. The nodes keep their own links.
    pub fn remove_sub_list(&mut self, nodes: &mut [VertexNode], start: usize, end: usize) {
        let (prev, next) = (nodes[start].prev, nodes[end].next);
        match prev {
            Some(prev) => nodes[prev].next = next,
            None => self.head = next,
        }
        match next {
            Some(next) => nodes[next].prev = prev,
            None => self.tail = prev,
        }
    }
}
