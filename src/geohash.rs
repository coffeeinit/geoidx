//! Standard geohash encode / decode / neighbours, built on the same grid as the index.

use crate::grid::{pack, unpack, Grid, Precision};
use crate::haversine::distance_m;
use crate::types::DecodeError;

const BASE32: &[u8; 32] = b"0123456789bcdefghjkmnpqrstuvwxyz";

/// Encode a point as a geohash of `precision` characters (clamped to `1..=12`).
pub fn encode(lat: f64, lon: f64, precision: u8) -> String {
    let p = Precision::new(precision.clamp(1, 12)).unwrap_or(Precision::P12);
    let grid = Grid::new(p);
    encode_cell(&grid, grid.cell_of(lat, lon))
}

/// Encode a grid cell id as a geohash string.
pub fn encode_cell(grid: &Grid, cell: u64) -> String {
    let p = grid.precision();
    let (x, y) = unpack(cell);
    let total = p.total_bits();
    let mut x_left = p.lon_bits();
    let mut y_left = p.lat_bits();
    let mut bits: u64 = 0;
    for i in 0..total {
        let bit = if i % 2 == 0 {
            x_left -= 1;
            (x >> x_left) & 1
        } else {
            y_left -= 1;
            (y >> y_left) & 1
        };
        bits = (bits << 1) | bit;
    }
    let n = p.get() as u32;
    (0..n)
        .map(|c| BASE32[((bits >> (5 * (n - 1 - c))) & 31) as usize] as char)
        .collect()
}

/// Parse a geohash into its grid and cell id.
pub fn decode_cell(hash: &str) -> Result<(Grid, u64), DecodeError> {
    let chars: Vec<char> = hash.chars().collect();
    if chars.is_empty() {
        return Err(DecodeError::Empty);
    }
    if chars.len() > 12 {
        return Err(DecodeError::TooLong);
    }
    let mut bits: u64 = 0;
    for &ch in &chars {
        let lower = ch.to_ascii_lowercase();
        let idx = BASE32
            .iter()
            .position(|&b| b as char == lower)
            .ok_or(DecodeError::InvalidChar(ch))?;
        bits = (bits << 5) | idx as u64;
    }
    let p = Precision::new(chars.len() as u8).ok_or(DecodeError::TooLong)?;
    let total = p.total_bits();
    let (mut x, mut y) = (0u64, 0u64);
    for i in 0..total {
        let bit = (bits >> (total - 1 - i)) & 1;
        if i % 2 == 0 {
            x = (x << 1) | bit;
        } else {
            y = (y << 1) | bit;
        }
    }
    Ok((Grid::new(p), pack(x, y)))
}

/// Decode a geohash to `(lat, lon, err_m)`: the cell center and the distance
/// in meters from the center to the farthest corner.
pub fn decode(hash: &str) -> Result<(f64, f64, f64), DecodeError> {
    let (grid, cell) = decode_cell(hash)?;
    let b = grid.bounds(cell);
    let (lat, lon) = grid.center(cell);
    let err =
        distance_m(lat, lon, b.lat_max, b.lon_max).max(distance_m(lat, lon, b.lat_min, b.lon_min));
    Ok((lat, lon, err))
}

/// The geohashes of the up-to-8 cells touching `hash`.
pub fn neighbors(hash: &str) -> Result<Vec<String>, DecodeError> {
    let (grid, cell) = decode_cell(hash)?;
    Ok(grid
        .neighbors(cell)
        .into_iter()
        .map(|n| encode_cell(&grid, n))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_vectors() {
        assert_eq!(encode(42.6, -5.6, 5), "ezs42");
        assert_eq!(encode(57.64911, 10.40744, 11), "u4pruydqqvj");
    }

    #[test]
    fn decode_golden() {
        let (lat, lon, err) = decode("ezs42").unwrap();
        assert!((lat - 42.605).abs() < 0.01, "{lat}");
        assert!((lon + 5.603).abs() < 0.01, "{lon}");
        assert!(err > 0.0 && err < 5_000.0, "{err}");
    }

    #[test]
    fn roundtrip_all_precisions() {
        for p in 1..=12u8 {
            let h = encode(12.9716, 77.5946, p);
            assert_eq!(h.len(), p as usize);
            let (lat, lon, err) = decode(&h).unwrap();
            let d = distance_m(12.9716, 77.5946, lat, lon);
            assert!(d <= err + 1e-3, "p={p} d={d} err={err}");
        }
    }

    #[test]
    fn decode_errors() {
        assert_eq!(decode(""), Err(DecodeError::Empty));
        assert_eq!(decode("ezs42ezs42ezs"), Err(DecodeError::TooLong));
        assert_eq!(decode("ezs4a"), Err(DecodeError::InvalidChar('a')));
    }

    #[test]
    fn decode_accepts_uppercase() {
        assert_eq!(decode("EZS42").unwrap(), decode("ezs42").unwrap());
    }

    #[test]
    fn neighbours_are_adjacent_and_distinct() {
        let n = neighbors("ezs42").unwrap();
        assert_eq!(n.len(), 8);
        assert!(!n.contains(&"ezs42".to_string()));
        let mut sorted = n.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 8);
    }
}
