//! Fixed-precision lat/lon grid.
//!
//! The grid uses the exact bit layout of a geohash: precision `Pn` means
//! `5 * n` bits, interleaved starting with longitude. So a grid cell *is* a
//! geohash cell, and [`geohash`](crate::geohash) and the index share one code
//! path (`cell_of`).

use crate::haversine::EARTH_RADIUS_M;

/// Meters per degree of latitude on the mean-radius sphere.
const M_PER_DEG: f64 = EARTH_RADIUS_M * core::f64::consts::PI / 180.0;

/// Grid precision, `P1` (coarsest) to `P12` (finest). Same meaning as the
/// length of a geohash string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Precision(u8);

macro_rules! precisions {
    ($($name:ident = $n:expr),* $(,)?) => {
        impl Precision {
            $(
                #[doc = concat!("Precision ", stringify!($n), ".")]
                pub const $name: Precision = Precision($n);
            )*
        }
    };
}

precisions!(
    P1 = 1,
    P2 = 2,
    P3 = 3,
    P4 = 4,
    P5 = 5,
    P6 = 6,
    P7 = 7,
    P8 = 8,
    P9 = 9,
    P10 = 10,
    P11 = 11,
    P12 = 12
);

impl Precision {
    /// `Some` for `1..=12`, otherwise `None`.
    pub const fn new(level: u8) -> Option<Precision> {
        if matches!(level, 1..=12) {
            Some(Precision(level))
        } else {
            None
        }
    }

    /// The numeric level, `1..=12`.
    pub const fn get(self) -> u8 {
        self.0
    }

    /// Total bits in a cell id (`5 * level`).
    pub const fn total_bits(self) -> u32 {
        self.0 as u32 * 5
    }

    /// Bits used for longitude (longitude gets the first bit, so it gets the extra one).
    pub const fn lon_bits(self) -> u32 {
        self.total_bits().div_ceil(2)
    }

    /// Bits used for latitude.
    pub const fn lat_bits(self) -> u32 {
        self.total_bits() / 2
    }

    /// Cell `(width, height)` in degrees.
    pub fn cell_size_deg(self) -> (f64, f64) {
        (
            360.0 / (1u64 << self.lon_bits()) as f64,
            180.0 / (1u64 << self.lat_bits()) as f64,
        )
    }

    /// Approximate cell `(width, height)` in meters at the equator. Width shrinks toward the poles.
    pub fn cell_size_m(self) -> (f64, f64) {
        let (w, h) = self.cell_size_deg();
        (w * M_PER_DEG, h * M_PER_DEG)
    }

    /// Pick the finest precision whose cell height is still at least `meters`.
    ///
    /// Rule of thumb: when cells are about as big as your typical query radius,
    /// a radius search touches only a handful of cells.
    pub fn for_radius_m(meters: f64) -> Precision {
        for level in (1..=12u8).rev() {
            let p = Precision(level);
            if p.cell_size_m().1 >= meters {
                return p;
            }
        }
        Precision::P1
    }
}

/// Lat/lon bounds of a cell, in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    /// Southern edge.
    pub lat_min: f64,
    /// Northern edge.
    pub lat_max: f64,
    /// Western edge.
    pub lon_min: f64,
    /// Eastern edge.
    pub lon_max: f64,
}

pub(crate) fn pack(x: u64, y: u64) -> u64 {
    (x << 32) | y
}

pub(crate) fn unpack(cell: u64) -> (u64, u64) {
    (cell >> 32, cell & 0xFFFF_FFFF)
}

/// Pure grid math. No allocation (except the ring helpers), no storage.
///
/// A cell id is a `u64`: `x << 32 | y`, where `x` is the longitude column and
/// `y` the latitude row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    precision: Precision,
    nx: u64,
    ny: u64,
    cell_w: f64,
    cell_h: f64,
}

impl Grid {
    /// Build the grid for a precision.
    pub fn new(precision: Precision) -> Grid {
        let nx = 1u64 << precision.lon_bits();
        let ny = 1u64 << precision.lat_bits();
        Grid {
            precision,
            nx,
            ny,
            cell_w: 360.0 / nx as f64,
            cell_h: 180.0 / ny as f64,
        }
    }

    /// The precision this grid was built with.
    pub fn precision(&self) -> Precision {
        self.precision
    }

    /// Number of columns (longitude cells).
    pub fn columns(&self) -> u64 {
        self.nx
    }

    /// Number of rows (latitude cells).
    pub fn rows(&self) -> u64 {
        self.ny
    }

    /// Cell width in degrees.
    pub fn cell_width_deg(&self) -> f64 {
        self.cell_w
    }

    /// Cell height in degrees.
    pub fn cell_height_deg(&self) -> f64 {
        self.cell_h
    }

    /// Column and row of the cell containing a point. Out-of-range input is clamped.
    pub fn xy_of(&self, lat: f64, lon: f64) -> (u64, u64) {
        let x = (((lon + 180.0) / self.cell_w).floor() as i64).clamp(0, self.nx as i64 - 1) as u64;
        let y = (((lat + 90.0) / self.cell_h).floor() as i64).clamp(0, self.ny as i64 - 1) as u64;
        (x, y)
    }

    /// Cell id of the cell containing a point.
    pub fn cell_of(&self, lat: f64, lon: f64) -> u64 {
        let (x, y) = self.xy_of(lat, lon);
        pack(x, y)
    }

    /// Cell id from a column and row (no range check).
    pub fn cell_from_xy(&self, x: u64, y: u64) -> u64 {
        pack(x, y)
    }

    /// Column and row of a cell id.
    pub fn cell_xy(&self, cell: u64) -> (u64, u64) {
        unpack(cell)
    }

    /// Column range and row range `((x_lo, x_hi), (y_lo, y_hi))` (inclusive) of the
    /// cells touched by a lat/lon box. Out-of-range input is clamped; a box whose
    /// `min` is above its `max` is treated as empty-width at `min`.
    fn bbox_ranges(
        &self,
        lat_min: f64,
        lat_max: f64,
        lon_min: f64,
        lon_max: f64,
    ) -> ((u64, u64), (u64, u64)) {
        let (x0, y0) = self.xy_of(lat_min, lon_min);
        let (x1, y1) = self.xy_of(lat_max.max(lat_min), lon_max.max(lon_min));
        ((x0, x1), (y0, y1))
    }

    /// How many cells [`cells_in_bbox`](Self::cells_in_bbox) would return, without
    /// allocating. Use it to guard against covering a huge box at a fine precision.
    pub fn bbox_cell_count(&self, lat_min: f64, lat_max: f64, lon_min: f64, lon_max: f64) -> u64 {
        let ((x0, x1), (y0, y1)) = self.bbox_ranges(lat_min, lat_max, lon_min, lon_max);
        (x1 - x0 + 1).saturating_mul(y1 - y0 + 1)
    }

    /// Every cell touched by the lat/lon box `[lat_min, lat_max] x [lon_min, lon_max]`.
    ///
    /// The box must not cross the antimeridian (`lon_min <= lon_max`); split such a
    /// box in two and call this once per half. This is the primitive for indexing
    /// shapes (circles, polygons, zones) by the cells they cover.
    pub fn cells_in_bbox(
        &self,
        lat_min: f64,
        lat_max: f64,
        lon_min: f64,
        lon_max: f64,
    ) -> Vec<u64> {
        let ((x0, x1), (y0, y1)) = self.bbox_ranges(lat_min, lat_max, lon_min, lon_max);
        let mut out = Vec::with_capacity(((x1 - x0 + 1) * (y1 - y0 + 1)).min(1 << 20) as usize);
        for y in y0..=y1 {
            for x in x0..=x1 {
                out.push(pack(x, y));
            }
        }
        out
    }

    /// Lat/lon bounds of a cell.
    pub fn bounds(&self, cell: u64) -> Bounds {
        let (x, y) = unpack(cell);
        Bounds {
            lat_min: -90.0 + y as f64 * self.cell_h,
            lat_max: -90.0 + (y + 1) as f64 * self.cell_h,
            lon_min: -180.0 + x as f64 * self.cell_w,
            lon_max: -180.0 + (x + 1) as f64 * self.cell_w,
        }
    }

    /// Center `(lat, lon)` of a cell.
    pub fn center(&self, cell: u64) -> (f64, f64) {
        let b = self.bounds(cell);
        ((b.lat_min + b.lat_max) / 2.0, (b.lon_min + b.lon_max) / 2.0)
    }

    /// The cells at Chebyshev distance exactly `k` from `cell` (a square ring).
    ///
    /// Longitude wraps around the antimeridian; latitude does not (rows beyond
    /// the poles are skipped). `k == 0` returns just `cell`. The result has
    /// about `8 * k` entries, so keep `k` reasonable.
    pub fn ring(&self, cell: u64, k: u32) -> Vec<u64> {
        if k == 0 {
            return vec![cell];
        }
        let (cx, cy) = unpack(cell);
        let (cx, cy, k) = (cx as i64, cy as i64, k as i64);
        let nx = self.nx as i64;
        let ny = self.ny as i64;
        let wrap = |x: i64| x.rem_euclid(nx) as u64;
        let mut out = Vec::with_capacity((8 * k).min(1 << 16) as usize);
        for dy in [-k, k] {
            let y = cy + dy;
            if y < 0 || y >= ny {
                continue;
            }
            for dx in -k..=k {
                out.push(pack(wrap(cx + dx), y as u64));
            }
        }
        for dy in (-k + 1)..k {
            let y = cy + dy;
            if y < 0 || y >= ny {
                continue;
            }
            out.push(pack(wrap(cx - k), y as u64));
            out.push(pack(wrap(cx + k), y as u64));
        }
        if 2 * k + 1 > nx {
            out.sort_unstable();
            out.dedup();
        }
        out
    }

    /// The cell plus `k` rings of neighbours: every cell within Chebyshev
    /// distance `k`. This is the primitive behind both `radius` and `nearest`.
    ///
    /// Longitude wraps; latitude is clamped at the poles. The result has
    /// `(2k + 1)^2` entries away from the poles.
    pub fn k_ring(&self, cell: u64, k: u32) -> Vec<u64> {
        let (cx, cy) = unpack(cell);
        let (cx, cy, k) = (cx as i64, cy as i64, k as i64);
        let nx = self.nx as i64;
        let ny = self.ny as i64;
        let y_lo = (cy - k).max(0);
        let y_hi = (cy + k).min(ny - 1);
        let mut out = Vec::new();
        for y in y_lo..=y_hi {
            if 2 * k + 1 >= nx {
                for x in 0..nx {
                    out.push(pack(x as u64, y as u64));
                }
            } else {
                for dx in -k..=k {
                    out.push(pack((cx + dx).rem_euclid(nx) as u64, y as u64));
                }
            }
        }
        out
    }

    /// The up-to-8 cells touching `cell` (fewer next to a pole).
    pub fn neighbors(&self, cell: u64) -> Vec<u64> {
        self.ring(cell, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p6_cell_size_matches_docs() {
        let (w, h) = Precision::P6.cell_size_m();
        assert!((w - 1221.0).abs() < 5.0, "{w}");
        assert!((h - 610.0).abs() < 5.0, "{h}");
    }

    #[test]
    fn point_is_inside_its_cell() {
        let g = Grid::new(Precision::P7);
        for &(lat, lon) in &[
            (12.97, 77.59),
            (-33.9, 151.2),
            (89.99, 179.99),
            (-90.0, -180.0),
            (90.0, 180.0),
        ] {
            let b = g.bounds(g.cell_of(lat, lon));
            assert!(
                lat >= b.lat_min - 1e-9 && lat <= b.lat_max + 1e-9,
                "{lat} {b:?}"
            );
            assert!(
                lon >= b.lon_min - 1e-9 && lon <= b.lon_max + 1e-9,
                "{lon} {b:?}"
            );
        }
    }

    #[test]
    fn ring_sizes() {
        let g = Grid::new(Precision::P6);
        let c = g.cell_of(12.97, 77.59);
        assert_eq!(g.ring(c, 0).len(), 1);
        assert_eq!(g.ring(c, 1).len(), 8);
        assert_eq!(g.ring(c, 2).len(), 16);
        assert_eq!(g.k_ring(c, 1).len(), 9);
        assert_eq!(g.k_ring(c, 2).len(), 25);
    }

    #[test]
    fn ring_wraps_the_antimeridian() {
        let g = Grid::new(Precision::P5);
        let c = g.cell_of(0.1, 179.99);
        let (cx, _) = g.cell_xy(c);
        assert_eq!(cx, g.columns() - 1);
        let has_wrapped = g.neighbors(c).iter().any(|&n| g.cell_xy(n).0 == 0);
        assert!(has_wrapped);
    }

    #[test]
    fn poles_have_fewer_neighbours() {
        let g = Grid::new(Precision::P5);
        let c = g.cell_of(89.99, 10.0);
        assert_eq!(g.neighbors(c).len(), 5);
    }

    #[test]
    fn precision_for_radius() {
        assert_eq!(Precision::for_radius_m(1_000.0), Precision::P5);
        assert_eq!(Precision::for_radius_m(100.0), Precision::P7);
    }
    #[test]
    fn bbox_covers_every_point_inside_it() {
        let g = Grid::new(Precision::P6);
        let (lat0, lat1, lon0, lon1) = (12.90, 13.00, 77.55, 77.65);
        let cells = g.cells_in_bbox(lat0, lat1, lon0, lon1);
        assert_eq!(
            cells.len() as u64,
            g.bbox_cell_count(lat0, lat1, lon0, lon1)
        );
        for i in 0..=20 {
            for j in 0..=20 {
                let lat = lat0 + (lat1 - lat0) * i as f64 / 20.0;
                let lon = lon0 + (lon1 - lon0) * j as f64 / 20.0;
                assert!(cells.contains(&g.cell_of(lat, lon)), "{lat},{lon}");
            }
        }
    }

    #[test]
    fn bbox_of_a_point_is_one_cell() {
        let g = Grid::new(Precision::P7);
        let cells = g.cells_in_bbox(12.97, 12.97, 77.59, 77.59);
        assert_eq!(cells, vec![g.cell_of(12.97, 77.59)]);
    }
}
