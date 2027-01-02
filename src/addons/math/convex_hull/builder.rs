//! The Quickhull iteration of `ConvexHull.js`: its private methods.

use super::vertex_list::{VertexList, VertexNode};
use super::{Face, HalfEdge};
use crate::math::{Line3, Plane, Vector3};

/// A point this many tolerances above a face is assigned to it without
/// looking for a face it is further from.
const CLEARLY_OUTSIDE_TOLERANCES: f64 = 1000.0;

/// The state three.js keeps on `ConvexHull` only while it computes.
pub(super) struct Builder<'a> {
    points: &'a [Vector3],
    nodes: Vec<VertexNode>,
    faces: Vec<BuildFace>,
    tolerance: f64,
    /// `[min, max]` vertex per axis.
    extremes: [[usize; 2]; 3],
    /// Vertices outside the hull, grouped by the face that sees them.
    assigned: VertexList,
    unassigned: VertexList,
}

/// A [`Face`] and its bookkeeping.
struct BuildFace {
    face: Face,
    /// The first vertex of this face's run in `assigned`.
    outside: Option<usize>,
    /// `Face.mark === Deleted`.
    deleted: bool,
}

/// `_computeHorizon()`'s frame: the edge to look at next, and the one that
/// ends the loop.
struct HorizonFrame {
    edge: HalfEdge,
    end: HalfEdge,
}

impl<'a> Builder<'a> {
    /// `_computeExtremes()`. `points` must not be empty.
    pub fn new(points: &'a [Vector3]) -> Self {
        let mut min = points[0];
        let mut max = points[0];
        let mut extremes = [[0, 0]; 3];
        for (i, point) in points.iter().enumerate() {
            for (axis, extreme) in extremes.iter_mut().enumerate() {
                let value = point.get_component(axis);
                if value < min.get_component(axis) {
                    min.set_component(axis, value);
                    extreme[0] = i;
                }
                if value > max.get_component(axis) {
                    max.set_component(axis, value);
                    extreme[1] = i;
                }
            }
        }

        // an epsilon scaled to the size of the coordinates
        let tolerance = 3.0
            * f64::EPSILON
            * (min.x.abs().max(max.x.abs())
                + min.y.abs().max(max.y.abs())
                + min.z.abs().max(max.z.abs()));

        Self {
            points,
            nodes: vec![VertexNode::default(); points.len()],
            faces: Vec::new(),
            tolerance,
            extremes,
            assigned: VertexList::default(),
            unassigned: VertexList::default(),
        }
    }

    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    /// `_compute()` — the hull's faces, none when the points span no plane.
    pub fn compute(mut self) -> Vec<Face> {
        let Some(tetrahedron) = self.find_tetrahedron() else {
            return Vec::new();
        };
        self.compute_initial_hull(tetrahedron);

        while let Some(vertex) = self.next_vertex_to_add() {
            self.add_vertex_to_hull(vertex);
        }
        self.reindex_faces()
    }

    fn distance(&self, face: usize, vertex: usize) -> f64 {
        self.faces[face]
            .face
            .distance_to_point(&self.points[vertex])
    }

    /// The first half of `_computeInitialHull()`: four extreme vertices.
    fn find_tetrahedron(&self) -> Option<[usize; 4]> {
        // 1. the two vertices with the greatest 1d separation
        let mut max_distance = 0.0;
        let mut axis = 0;
        for (i, [min, max]) in self.extremes.into_iter().enumerate() {
            let distance = self.points[max].get_component(i) - self.points[min].get_component(i);
            if distance > max_distance {
                max_distance = distance;
                axis = i;
            }
        }
        let [v0, v1] = self.extremes[axis];

        // 2. the one farthest to the line formed by 'v0' and 'v1'
        let mut max_distance = 0.0;
        let mut v2 = None;
        let line = Line3::new(self.points[v0], self.points[v1]);
        for (i, point) in self.points.iter().enumerate() {
            if i != v0 && i != v1 {
                let distance = line
                    .closest_point_to_point(point, true)
                    .distance_to_squared(point);
                if distance > max_distance {
                    max_distance = distance;
                    v2 = Some(i);
                }
            }
        }
        let v2 = v2?;

        // 3. the one farthest to the plane 'v0', 'v1', 'v2'
        let mut max_distance = -1.0;
        let mut v3 = None;
        let plane = self.plane(v0, v1, v2);
        for (i, point) in self.points.iter().enumerate() {
            if i != v0 && i != v1 && i != v2 {
                let distance = plane.distance_to_point(point).abs();
                if distance > max_distance {
                    max_distance = distance;
                    v3 = Some(i);
                }
            }
        }
        Some([v0, v1, v2, v3?])
    }

    fn plane(&self, a: usize, b: usize, c: usize) -> Plane {
        let mut plane = Plane::default();
        plane.set_from_coplanar_points(&self.points[a], &self.points[b], &self.points[c]);
        plane
    }

    /// The second half of `_computeInitialHull()`: the tetrahedron's faces,
    /// and each remaining vertex assigned to the face it is farthest from.
    fn compute_initial_hull(&mut self, [v0, v1, v2, v3]: [usize; 4]) {
        let edge = HalfEdge::new;
        if self.plane(v0, v1, v2).distance_to_point(&self.points[v3]) < 0.0 {
            // the face does not see the point: its normal points outside
            self.create_face([v0, v1, v2]);
            self.create_face([v3, v1, v0]);
            self.create_face([v3, v2, v1]);
            self.create_face([v3, v0, v2]);
            for i in 0..3 {
                let j = (i + 1) % 3;
                self.set_twin(edge(i + 1, 2), edge(0, j));
                self.set_twin(edge(i + 1, 1), edge(j + 1, 0));
            }
        } else {
            // the face sees the point: its normal points inside
            self.create_face([v0, v2, v1]);
            self.create_face([v3, v0, v1]);
            self.create_face([v3, v1, v2]);
            self.create_face([v3, v2, v0]);
            for i in 0..3 {
                let j = (i + 1) % 3;
                self.set_twin(edge(i + 1, 2), edge(0, 3 - i));
                self.set_twin(edge(i + 1, 0), edge(j + 1, 1));
            }
        }

        for vertex in 0..self.points.len() {
            if [v0, v1, v2, v3].contains(&vertex) {
                continue;
            }
            let mut max_distance = self.tolerance;
            let mut max_face = None;
            for face in 0..self.faces.len() {
                let distance = self.distance(face, vertex);
                if distance > max_distance {
                    max_distance = distance;
                    max_face = Some(face);
                }
            }
            if let Some(face) = max_face {
                self.add_vertex_to_face(vertex, face);
            }
        }
    }

    fn create_face(&mut self, heads: [usize; 3]) -> usize {
        self.faces.push(BuildFace {
            face: Face::new(self.points, heads),
            outside: None,
            deleted: false,
        });
        self.faces.len() - 1
    }

    fn twin(&self, edge: HalfEdge) -> HalfEdge {
        self.faces[edge.face].face.twins[edge.edge]
    }

    fn set_twin(&mut self, a: HalfEdge, b: HalfEdge) {
        self.faces[a.face].face.twins[a.edge] = b;
        self.faces[b.face].face.twins[b.edge] = a;
    }

    fn add_vertex_to_face(&mut self, vertex: usize, face: usize) {
        self.nodes[vertex].face = Some(face);
        match self.faces[face].outside {
            Some(outside) => self
                .assigned
                .insert_before(&mut self.nodes, outside, vertex),
            None => self.assigned.append(&mut self.nodes, vertex),
        }
        self.faces[face].outside = Some(vertex);
    }

    /// The vertex after `vertex` in the run of `face`.
    fn next_of_face(&self, vertex: usize, face: usize) -> Option<usize> {
        self.nodes[vertex]
            .next
            .filter(|&next| self.nodes[next].face == Some(face))
    }

    fn remove_vertex_from_face(&mut self, vertex: usize, face: usize) {
        if self.faces[face].outside == Some(vertex) {
            self.faces[face].outside = self.next_of_face(vertex, face);
        }
        self.assigned
            .remove_sub_list(&mut self.nodes, vertex, vertex);
    }

    /// `_deleteFaceVertices( face )`: moves the face's run to `unassigned`.
    fn delete_face_vertices(&mut self, face: usize) {
        let Some(start) = self.faces[face].outside.take() else {
            return;
        };
        let mut end = start;
        while let Some(next) = self.next_of_face(end, face) {
            end = next;
        }
        self.assigned.remove_sub_list(&mut self.nodes, start, end);
        self.nodes[start].prev = None;
        self.nodes[end].next = None;
        self.unassigned.append_chain(&mut self.nodes, start);
    }

    /// `_nextVertexToAdd()`: the farthest vertex that the first face with any
    /// can see.
    fn next_vertex_to_add(&self) -> Option<usize> {
        let first = self.assigned.first()?;
        let face = self.nodes[first].face?;

        let mut eye_vertex = None;
        let mut max_distance = 0.0;
        let mut next = self.faces[face].outside;
        while let Some(vertex) = next {
            let distance = self.distance(face, vertex);
            if distance > max_distance {
                max_distance = distance;
                eye_vertex = Some(vertex);
            }
            next = self.next_of_face(vertex, face);
        }
        eye_vertex
    }

    fn add_vertex_to_hull(&mut self, eye_vertex: usize) {
        self.unassigned.clear();
        let Some(face) = self.nodes[eye_vertex].face else {
            return;
        };
        // so that it can't be added to the 'unassigned' vertex list
        self.remove_vertex_from_face(eye_vertex, face);

        let horizon = self.compute_horizon(eye_vertex, face);
        let new_faces = self.add_new_faces(eye_vertex, &horizon);
        self.resolve_unassigned_points(new_faces);
    }

    /// `_computeHorizon()`: deletes every face that sees `eye_vertex` and
    /// returns the edges around them. Its recursion is a stack here, so its
    /// depth is not bounded by the thread's.
    fn compute_horizon(&mut self, eye_vertex: usize, face: usize) -> Vec<HalfEdge> {
        let mut horizon = Vec::new();
        self.delete_face(face);
        let first = HalfEdge::new(face, 0);
        let mut stack = vec![HorizonFrame {
            edge: first,
            end: first,
        }];

        while let Some(mut frame) = stack.pop() {
            let edge = frame.edge;
            frame.edge = edge.next();
            if frame.edge != frame.end {
                stack.push(frame);
            }

            let twin = self.twin(edge);
            if self.faces[twin.face].deleted {
                continue;
            }
            if self.distance(twin.face, eye_vertex) > self.tolerance {
                self.delete_face(twin.face);
                // 'twin' was already analyzed
                stack.push(HorizonFrame {
                    edge: twin.next(),
                    end: twin,
                });
            } else {
                horizon.push(edge);
            }
        }
        horizon
    }

    fn delete_face(&mut self, face: usize) {
        self.delete_face_vertices(face);
        self.faces[face].deleted = true;
    }

    /// `_addNewFaces()`: a fan from `eye_vertex` to the horizon.
    fn add_new_faces(&mut self, eye_vertex: usize, horizon: &[HalfEdge]) -> std::ops::Range<usize> {
        let first = self.faces.len();
        for &edge in horizon {
            let head = self.faces[edge.face].face.heads[edge.edge];
            let prev = edge.prev();
            let tail = self.faces[prev.face].face.heads[prev.edge];
            let face = self.create_face([eye_vertex, tail, head]);
            self.set_twin(HalfEdge::new(face, 2), self.twin(edge));
            if face > first {
                self.set_twin(HalfEdge::new(face, 1), HalfEdge::new(face - 1, 0));
            }
        }
        let end = self.faces.len();
        // final join of the new faces
        if end > first {
            self.set_twin(HalfEdge::new(first, 1), HalfEdge::new(end - 1, 0));
        }
        first..end
    }

    fn resolve_unassigned_points(&mut self, new_faces: std::ops::Range<usize>) {
        let mut next = self.unassigned.first();
        while let Some(vertex) = next {
            next = self.nodes[vertex].next;

            let mut max_distance = self.tolerance;
            let mut max_face = None;
            for face in new_faces.clone() {
                let distance = self.distance(face, vertex);
                if distance > max_distance {
                    max_distance = distance;
                    max_face = Some(face);
                }
                if max_distance > CLEARLY_OUTSIDE_TOLERANCES * self.tolerance {
                    break;
                }
            }
            // none e.g. if there are identical vertices
            if let Some(face) = max_face {
                self.add_vertex_to_face(vertex, face);
            }
        }
    }

    /// `_reindexFaces()`: the faces left, with their twins renumbered.
    fn reindex_faces(self) -> Vec<Face> {
        let mut count = 0;
        let new_index: Vec<usize> = self
            .faces
            .iter()
            .map(|face| {
                let index = count;
                count += usize::from(!face.deleted);
                index
            })
            .collect();

        self.faces
            .into_iter()
            .filter(|face| !face.deleted)
            .map(|BuildFace { mut face, .. }| {
                for twin in &mut face.twins {
                    twin.face = new_index[twin.face];
                }
                face
            })
            .collect()
    }
}
