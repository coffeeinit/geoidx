//! The spatial index: insert, remove, radius, nearest.

use std::collections::HashMap;
use std::f64::consts::FRAC_PI_2;

use crate::grid::{pack, Grid, Precision};
use crate::haversine::{distance_m, EARTH_RADIUS_M};
use crate::store::{CellStore, HashMapStore};
use crate::types::{valid_coord, Hit, InsertError, Point};

/// A point index over a fixed-precision grid.
///
/// `S` is where points are stored; it defaults to an in-memory [`HashMapStore`].
#[derive(Debug, Clone)]
pub struct Index<S: CellStore = HashMapStore> {
    grid: Grid,
    store: S,
    cell_of_id: HashMap<u64, u64>,
}

impl Index<HashMapStore> {
    /// A fresh in-memory index.
    pub fn new(precision: Precision) -> Self {
        Self::with_store(precision, HashMapStore::new())
    }
}

impl<S: CellStore> Index<S> {
    /// Build an index on a custom store. The store must be empty.
    pub fn with_store(precision: Precision, store: S) -> Self {
        Index {
            grid: Grid::new(precision),
            store,
            cell_of_id: HashMap::new(),
        }
    }

    /// The grid math this index uses (cell ids, `k_ring`, bounds, ...).
    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    /// Number of points.
    pub fn len(&self) -> usize {
        self.cell_of_id.len()
    }

    /// True when the index holds no points.
    pub fn is_empty(&self) -> bool {
        self.cell_of_id.is_empty()
    }

    /// True when a point with this id is stored.
    pub fn contains(&self, id: u64) -> bool {
        self.cell_of_id.contains_key(&id)
    }

    /// Points stored in one grid cell.
    pub fn cell_points(&self, cell: u64) -> &[Point] {
        self.store.get(cell)
    }

    /// Insert a point. Re-inserting an existing id moves that point.
    pub fn insert(&mut self, point: Point) -> Result<(), InsertError> {
        if !(point.lat.is_finite() && (-90.0..=90.0).contains(&point.lat)) {
            return Err(InsertError::InvalidLatitude);
        }
        if !(point.lon.is_finite() && (-180.0..=180.0).contains(&point.lon)) {
            return Err(InsertError::InvalidLongitude);
        }
        let cell = self.grid.cell_of(point.lat, point.lon);
        if let Some(old) = self.cell_of_id.insert(point.id, cell) {
            self.store.remove(old, point.id);
        }
        self.store.insert(cell, point);
        Ok(())
    }

    /// Remove a point by id. Empty cells are dropped.
    pub fn remove(&mut self, id: u64) -> Option<Point> {
        let cell = self.cell_of_id.remove(&id)?;
        self.store.remove(cell, id)
    }

    /// Every point within `meters` of `(lat, lon)`, nearest first. Exact.
    pub fn radius(&self, lat: f64, lon: f64, meters: f64) -> Vec<Hit> {
        if !valid_coord(lat, lon) || meters.is_nan() || meters < 0.0 {
            return Vec::new();
        }
        let g = &self.grid;
        let ang = meters / EARTH_RADIUS_M;
        let mut hits = Vec::new();

        if ang >= FRAC_PI_2 {
            self.scan_all(lat, lon, Some(meters), &mut hits);
            sort_hits(&mut hits);
            return hits;
        }

        let pad = 1e-9;
        let lat_r = lat.to_radians();
        let lo = lat_r - ang;
        let hi = lat_r + ang;
        // The circle contains a pole: every longitude is in range.
        let full_lon = hi >= FRAC_PI_2 || lo <= -FRAC_PI_2;
        let lat_lo = (lo.to_degrees() - pad).max(-90.0);
        let lat_hi = (hi.to_degrees() + pad).min(90.0);
        let y_lo = g.xy_of(lat_lo, lon).1 as i64;
        let y_hi = g.xy_of(lat_hi, lon).1 as i64;
        let nx = g.columns() as i64;

        let (x_lo, ncols, all_cols) = if full_lon {
            (0, nx, true)
        } else {
            let dlon = (ang.sin() / lat_r.cos()).min(1.0).asin().to_degrees() + pad;
            let a = ((lon - dlon + 180.0) / g.cell_width_deg()).floor() as i64;
            let b = ((lon + dlon + 180.0) / g.cell_width_deg()).floor() as i64;
            let span = b - a + 1;
            if span >= nx {
                (0, nx, true)
            } else {
                (a, span, false)
            }
        };

        let nrows = y_hi - y_lo + 1;
        let work = ncols as u128 * nrows as u128;
        if work > self.store.cell_count() as u128 {
            // Scanning the box would touch more cells than exist: just walk the points.
            self.scan_all(lat, lon, Some(meters), &mut hits);
        } else {
            for y in y_lo..=y_hi {
                for i in 0..ncols {
                    let x = if all_cols {
                        i
                    } else {
                        (x_lo + i).rem_euclid(nx)
                    };
                    for p in self.store.get(pack(x as u64, y as u64)) {
                        let d = distance_m(lat, lon, p.lat, p.lon);
                        if d <= meters {
                            hits.push(Hit {
                                id: p.id,
                                lat: p.lat,
                                lon: p.lon,
                                distance_m: d,
                            });
                        }
                    }
                }
            }
        }
        sort_hits(&mut hits);
        hits
    }

    /// The `k` points nearest to `(lat, lon)`, nearest first. Exact.
    ///
    /// Expands square rings of cells outward and stops as soon as the k-th best
    /// point is closer than anything in the next ring could be.
    pub fn nearest(&self, lat: f64, lon: f64, k: usize) -> Vec<Hit> {
        if k == 0 || self.is_empty() || !valid_coord(lat, lon) {
            return Vec::new();
        }
        let g = &self.grid;
        let (cx, cy) = g.xy_of(lat, lon);
        let center = pack(cx, cy);
        let occupied = self.store.cell_count();

        let mut cand: Vec<Hit> = Vec::new();
        let mut scanned = 0usize;
        let mut r: u32 = 0;

        loop {
            if scanned > occupied {
                // The rings now cover more cells than the index has: walk the points instead.
                cand.clear();
                self.scan_all(lat, lon, None, &mut cand);
                sort_hits(&mut cand);
                cand.truncate(k);
                break;
            }

            let cells = if r == 0 {
                vec![center]
            } else {
                g.ring(center, r)
            };
            scanned += cells.len();
            for c in cells {
                for p in self.store.get(c) {
                    cand.push(Hit {
                        id: p.id,
                        lat: p.lat,
                        lon: p.lon,
                        distance_m: distance_m(lat, lon, p.lat, p.lon),
                    });
                }
            }
            sort_hits(&mut cand);
            // Near the antimeridian on coarse grids a ring can revisit cells; drop repeated ids.
            cand.dedup_by_key(|h| h.id);
            cand.truncate(k);

            let bound = self.block_lower_bound(lat, lon, cx, cy, r);
            if bound.is_infinite() {
                break; // the block already covers the whole globe
            }
            if cand.len() >= k && cand[k - 1].distance_m < bound {
                break;
            }
            r += 1;
        }
        cand
    }

    /// Lower bound, in meters, on the distance from the query to any point
    /// outside the square block of cells within `r` rings of `(cx, cy)`.
    fn block_lower_bound(&self, lat: f64, lon: f64, cx: u64, cy: u64, r: u32) -> f64 {
        let g = &self.grid;
        let (cx, cy, r) = (cx as i64, cy as i64, r as i64);
        let nx = g.columns() as i64;
        let ny = g.rows() as i64;
        let mut bound = f64::INFINITY;

        if cy - r > 0 {
            let lat_s = -90.0 + (cy - r) as f64 * g.cell_height_deg();
            bound = bound.min((lat - lat_s).max(0.0).to_radians() * EARTH_RADIUS_M);
        }
        if cy + r < ny - 1 {
            let lat_n = -90.0 + (cy + r + 1) as f64 * g.cell_height_deg();
            bound = bound.min((lat_n - lat).max(0.0).to_radians() * EARTH_RADIUS_M);
        }
        if 2 * r + 1 < nx {
            let lon_w = -180.0 + (cx - r) as f64 * g.cell_width_deg();
            let lon_e = -180.0 + (cx + r + 1) as f64 * g.cell_width_deg();
            let cos_lat = lat.to_radians().cos();
            for dl in [lon - lon_w, lon_e - lon] {
                let s = (cos_lat * dl.max(0.0).to_radians().sin().abs()).min(1.0);
                bound = bound.min(s.asin() * EARTH_RADIUS_M);
            }
        }
        bound
    }

    /// Visit every point; keep those within `max_m` (or all when `None`).
    fn scan_all(&self, lat: f64, lon: f64, max_m: Option<f64>, out: &mut Vec<Hit>) {
        self.store.for_each_point(&mut |p| {
            let d = distance_m(lat, lon, p.lat, p.lon);
            if max_m.map_or(true, |m| d <= m) {
                out.push(Hit {
                    id: p.id,
                    lat: p.lat,
                    lon: p.lon,
                    distance_m: d,
                });
            }
        });
    }
}

fn sort_hits(hits: &mut [Hit]) {
    hits.sort_by(|a, b| a.distance_m.total_cmp(&b.distance_m).then(a.id.cmp(&b.id)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Index {
        let mut idx = Index::new(Precision::P6);
        idx.insert(Point::new(1, 12.9716, 77.5946)).unwrap(); // Bengaluru
        idx.insert(Point::new(2, 19.0760, 72.8777)).unwrap(); // Mumbai
        idx.insert(Point::new(3, 28.6139, 77.2090)).unwrap(); // Delhi
        idx
    }

    #[test]
    fn radius_basic() {
        let idx = sample();
        let hits = idx.radius(12.9716, 77.5946, 50_000.0);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, 1);
        let wide = idx.radius(12.9716, 77.5946, 1_000_000.0);
        assert_eq!(wide.iter().map(|h| h.id).collect::<Vec<_>>(), vec![1, 2]);
    }

    #[test]
    fn nearest_basic() {
        let idx = sample();
        let k = idx.nearest(28.6139, 77.2090, 3);
        assert_eq!(k.len(), 3);
        assert_eq!(k[0].id, 3);
        assert!(k.windows(2).all(|w| w[0].distance_m <= w[1].distance_m));
    }

    #[test]
    fn nearest_k_larger_than_len() {
        let idx = sample();
        assert_eq!(idx.nearest(0.0, 0.0, 10).len(), 3);
    }

    #[test]
    fn rejects_bad_coordinates() {
        let mut idx = Index::new(Precision::P6);
        assert_eq!(
            idx.insert(Point::new(1, 91.0, 0.0)),
            Err(InsertError::InvalidLatitude)
        );
        assert_eq!(
            idx.insert(Point::new(1, 0.0, 181.0)),
            Err(InsertError::InvalidLongitude)
        );
        assert_eq!(
            idx.insert(Point::new(1, f64::NAN, 0.0)),
            Err(InsertError::InvalidLatitude)
        );
        assert!(idx.is_empty());
    }

    #[test]
    fn reinsert_moves_and_remove_works() {
        let mut idx = sample();
        idx.insert(Point::new(1, 28.6, 77.2)).unwrap();
        assert_eq!(idx.len(), 3);
        assert_eq!(idx.radius(28.6, 77.2, 5_000.0).len(), 2); // 1 (moved) + 3 (Delhi)
        let removed = idx.remove(1).unwrap();
        assert_eq!(removed.id, 1);
        assert!(!idx.contains(1));
        assert_eq!(idx.len(), 2);
        assert!(idx.remove(1).is_none());
    }

    #[test]
    fn empty_index_is_fine() {
        let idx = Index::new(Precision::P8);
        assert!(idx.nearest(1.0, 1.0, 5).is_empty());
        assert!(idx.radius(1.0, 1.0, 1_000.0).is_empty());
    }
}
