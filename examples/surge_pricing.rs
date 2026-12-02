//! 2. Surge pricing heatmap (demand vs supply per cell).
//!
//! Uses the pure `Grid` math (no index needed): bucket riders and drivers into
//! cells, smooth with `k_ring`, label hot cells with geohash strings.
//!
//! Run: `cargo run --example surge_pricing`

use std::collections::HashMap;

use geoidx::{geohash, Grid, Precision};

#[path = "common/mod.rs"]
mod common;
use common::{banner, scatter, Rng, BENGALURU};

pub fn run() {
    banner("2. SURGE PRICING: demand/supply heatmap with Grid + k_ring");

    let grid = Grid::new(Precision::P6); // ~1.2 km x 610 m cells
    let mut rng = Rng::new(7);

    let hotspots = [
        ("Koramangala", (12.9352, 77.6245), 1_200.0),
        ("Indiranagar", (12.9784, 77.6408), 1_200.0),
        ("MG Road", (12.9756, 77.6065), 1_000.0),
        ("Whitefield", (12.9698, 77.7500), 1_500.0),
    ];

    let mut demand: HashMap<u64, u32> = HashMap::new();
    let mut supply: HashMap<u64, u32> = HashMap::new();

    // 3,000 ride requests clustered on the hotspots (40 / 25 / 25 / 10 %).
    for _ in 0..3_000 {
        let roll = rng.below(100);
        let h = match roll {
            0..=39 => 0,
            40..=64 => 1,
            65..=89 => 2,
            _ => 3,
        };
        let (_, center, spread) = hotspots[h];
        let (lat, lon) = scatter(&mut rng, center, spread);
        *demand.entry(grid.cell_of(lat, lon)).or_default() += 1;
    }
    // 8,000 idle drivers spread evenly over the metro area.
    for _ in 0..8_000 {
        let (lat, lon) = scatter(&mut rng, BENGALURU, 20_000.0);
        *supply.entry(grid.cell_of(lat, lon)).or_default() += 1;
    }

    // Smooth each demand cell with its 8 neighbours so surge zones are not jittery.
    let sum_around = |map: &HashMap<u64, u32>, cell: u64| -> u32 {
        grid.k_ring(cell, 1)
            .iter()
            .map(|c| map.get(c).copied().unwrap_or(0))
            .sum()
    };

    let mut zones: Vec<(u64, u32, u32, f64)> = demand
        .keys()
        .map(|&cell| {
            let d = sum_around(&demand, cell);
            let s = sum_around(&supply, cell);
            let ratio = d as f64 / s.max(1) as f64;
            // No surge up to 2 riders per driver, then +0.1x per extra rider-per-driver, capped at 3.0x.
            let mult = (1.0 + 0.1 * (ratio - 2.0)).clamp(1.0, 3.0);
            (cell, d, s, (mult * 10.0).round() / 10.0)
        })
        .collect();
    zones.sort_by(|a, b| b.3.total_cmp(&a.3).then(b.1.cmp(&a.1)));

    let surging = zones.iter().filter(|z| z.3 > 1.0).count();
    println!(
        "{} cells with demand, {} are surging. Top 8 zones:\n",
        zones.len(),
        surging
    );
    println!(
        "{:<10} {:>18} {:>8} {:>8} {:>7}",
        "geohash", "center", "riders", "drivers", "surge"
    );
    for (cell, d, s, mult) in zones.iter().take(8) {
        let (lat, lon) = grid.center(*cell);
        println!(
            "{:<10} {:>8.4},{:>8.4} {:>8} {:>8} {:>6.1}x",
            geohash::encode_cell(&grid, *cell),
            lat,
            lon,
            d,
            s,
            mult
        );
    }
}

fn main() {
    run();
}
