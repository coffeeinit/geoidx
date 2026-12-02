//! 4. Ride pooling / batching (UberPool, Ola Share, Lyft Shared).
//!
//! Greedy matching: take a rider, find others within walking distance using
//! `radius`, group up to 3, remove them from the pool, repeat.
//!
//! Run: `cargo run --example ride_pooling`

use geoidx::{Index, Point, Precision};

#[path = "common/mod.rs"]
mod common;
use common::{banner, scatter, Rng};

pub fn run() {
    banner("4. RIDE POOLING: group nearby riders into shared cars");

    let mut rng = Rng::new(99);
    let center = (12.9352, 77.6245); // Koramangala evening peak
    let riders_total = 60u64;
    let max_walk_m = 600.0;
    let seats = 3usize;

    let mut waiting = Index::new(Precision::P6);
    let mut all = Vec::new();
    for id in 1..=riders_total {
        let (lat, lon) = scatter(&mut rng, center, 2_500.0);
        let p = Point::new(id, lat, lon);
        waiting.insert(p).unwrap();
        all.push(p);
    }
    println!(
        "{riders_total} riders waiting, max {max_walk_m:.0} m between pickups, {seats} seats per car\n"
    );

    let mut pools: Vec<Vec<u64>> = Vec::new();
    let mut walk_sum = 0.0;
    let mut walk_n = 0usize;

    for seed in &all {
        if !waiting.contains(seed.id) {
            continue; // already pooled
        }
        waiting.remove(seed.id);
        let mut pool = vec![seed.id];
        // Everyone close to the seed rider, nearest first (the seed itself is gone).
        for h in waiting.radius(seed.lat, seed.lon, max_walk_m) {
            if pool.len() == seats {
                break;
            }
            pool.push(h.id);
            walk_sum += h.distance_m;
            walk_n += 1;
        }
        for id in &pool[1..] {
            waiting.remove(*id);
        }
        pools.push(pool);
    }

    let shared = pools.iter().filter(|p| p.len() > 1).count();
    let solo = pools.len() - shared;
    println!("Cars needed: {} (instead of {riders_total})", pools.len());
    println!("  shared cars: {shared}, solo cars: {solo}");
    println!(
        "  vehicles saved: {} ({:.0}%)",
        riders_total as usize - pools.len(),
        100.0 * (riders_total as usize - pools.len()) as f64 / riders_total as f64
    );
    if walk_n > 0 {
        println!(
            "  average pickup spread from the lead rider: {:.0} m",
            walk_sum / walk_n as f64
        );
    }
    println!("\nFirst 6 pools (rider ids):");
    for (i, p) in pools.iter().take(6).enumerate() {
        println!("  car {:>2}: {:?}", i + 1, p);
    }
}

fn main() {
    run();
}
