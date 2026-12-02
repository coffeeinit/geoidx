//! # geoidx
//!
//! Hand-written geospatial index in pure Rust. Own geohash + grid algorithm, no
//! H3, no S2, no C dependencies. Point cloud in, nearest-k or radius hits out.
//!
//! ```
//! use geoidx::{Index, Point, Precision};
//!
//! let mut idx = Index::new(Precision::P6);
//! idx.insert(Point::new(1, 12.9716, 77.5946)).unwrap(); // Bengaluru
//! idx.insert(Point::new(2, 19.0760, 72.8777)).unwrap(); // Mumbai
//!
//! let hits = idx.radius(12.9716, 77.5946, 50_000.0);
//! assert_eq!(hits.len(), 1);
//! assert_eq!(hits[0].id, 1);
//!
//! let nearest = idx.nearest(19.0, 72.8, 2);
//! assert_eq!(nearest[0].id, 2);
//! ```
//!
//! The crate is layered so each piece is usable on its own:
//!
//! * [`Grid`]: pure cell math (`cell_of`, `k_ring`, `bounds`), no storage.
//! * [`CellStore`]: where points live; [`HashMapStore`] is the default.
//! * [`Index`]: radius and nearest search on top of the two.
//! * [`geohash`]: standard geohash strings, sharing the grid's code path.

#![forbid(unsafe_code)]

pub mod geohash;
mod grid;
pub mod haversine;
mod index;
mod store;
mod types;

pub use grid::{Bounds, Grid, Precision};
pub use haversine::{distance_m, EARTH_RADIUS_M};
pub use index::Index;
pub use store::{CellStore, HashMapStore};
pub use types::{DecodeError, Hit, InsertError, Point};

#[cfg(test)]
mod tests;
