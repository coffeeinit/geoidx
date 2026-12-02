//! Pluggable storage behind [`Index`](crate::Index).

use std::collections::HashMap;

use crate::types::Point;

/// Where the points of an index live, keyed by grid cell.
///
/// The index does all the geometry; a store only has to put points in cells and
/// hand them back. Implement this to back an index with something other than a
/// `HashMap` (a sorted KV store, a memory-mapped file, ...).
pub trait CellStore {
    /// Add a point to a cell.
    fn insert(&mut self, cell: u64, point: Point);
    /// Remove the point with `id` from `cell`.
    fn remove(&mut self, cell: u64, id: u64) -> Option<Point>;
    /// Points in a cell (empty slice if none).
    fn get(&self, cell: u64) -> &[Point];
    /// Number of non-empty cells.
    fn cell_count(&self) -> usize;
    /// Visit every stored point.
    fn for_each_point(&self, f: &mut dyn FnMut(&Point));
}

/// The default in-memory store.
#[derive(Debug, Default, Clone)]
pub struct HashMapStore {
    cells: HashMap<u64, Vec<Point>>,
}

impl HashMapStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }
}

impl CellStore for HashMapStore {
    fn insert(&mut self, cell: u64, point: Point) {
        self.cells.entry(cell).or_default().push(point);
    }

    fn remove(&mut self, cell: u64, id: u64) -> Option<Point> {
        let v = self.cells.get_mut(&cell)?;
        let pos = v.iter().position(|p| p.id == id)?;
        let p = v.swap_remove(pos);
        if v.is_empty() {
            self.cells.remove(&cell);
        }
        Some(p)
    }

    fn get(&self, cell: u64) -> &[Point] {
        self.cells.get(&cell).map(Vec::as_slice).unwrap_or(&[])
    }

    fn cell_count(&self) -> usize {
        self.cells.len()
    }

    fn for_each_point(&self, f: &mut dyn FnMut(&Point)) {
        for v in self.cells.values() {
            for p in v {
                f(p);
            }
        }
    }
}
