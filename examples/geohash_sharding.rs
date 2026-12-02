//! 5. Geohash sharding (how big ride and delivery platforms split cities).
//!
//! * shard key = geohash prefix, so nearby drivers land on the same shard
//! * every shard owns its own `Index`
//! * a query asks its own shard plus the neighbouring prefixes
//! * the merged answer is checked against one global index
//!
//! Run: `cargo run --example geohash_sharding`

use std::collections::{BTreeMap, HashMap};

use geoidx::{distance_m, geohash, Index, Point, Precision};

#[path = "common/mod.rs"]
mod common;
use common::{banner, scatter, Rng};

const SHARDS: u64 = 4;
const PREFIX_LEN: u8 = 4; // ~39 km x 20 km cells

/// FNV-1a, stable across runs and machines (std's hasher is not).
fn fnv(s: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn shard_of(prefix: &str) -> usize {
    (fnv(prefix) % SHARDS) as usize
}

pub fn run() {
    banner("5. GEOHASH SHARDING: split drivers across shards, query neighbours");

    let cities = [
        ("Bengaluru", (12.9716, 77.5946)),
        ("Mysuru", (12.2958, 76.6394)),
        ("Chennai", (13.0827, 80.2707)),
        ("Hyderabad", (17.3850, 78.4867)),
    ];

    let mut rng = Rng::new(5);
    let mut shards: Vec<Index> = (0..SHARDS).map(|_| Index::new(Precision::P7)).collect();
    let mut global = Index::new(Precision::P7); // ground truth for the check
    let mut per_prefix: BTreeMap<String, u32> = BTreeMap::new();

    let mut id = 0u64;
    for (_, center) in cities {
        for _ in 0..1_500 {
            id += 1;
            let (lat, lon) = scatter(&mut rng, center, 25_000.0);
            let p = Point::new(id, lat, lon);
            global.insert(p).unwrap();
            let prefix = geohash::encode(lat, lon, PREFIX_LEN);
            shards[shard_of(&prefix)].insert(p).unwrap();
            *per_prefix.entry(prefix).or_default() += 1;
        }
    }

    println!(
        "{id} drivers, {} geohash-{PREFIX_LEN} prefixes, {SHARDS} shards",
        per_prefix.len()
    );
    let mut load: HashMap<usize, usize> = HashMap::new();
    for (i, s) in shards.iter().enumerate() {
        load.insert(i, s.len());
    }
    for i in 0..SHARDS as usize {
        println!("  shard {i}: {:>5} drivers", load[&i]);
    }

    // Radius query = own prefix + any neighbour prefix the circle can reach.
    let query_radius = 3_000.0;
    let queries = [
        ("Bengaluru (MG Road)", (12.9756, 77.6065)),
        ("Mysuru palace", (12.3052, 76.6552)),
        ("Chennai Central", (13.0827, 80.2707)),
        ("Hyderabad Charminar", (17.3616, 78.4747)),
    ];
    println!("\nRadius {query_radius:.0} m, routed by geohash prefix:");
    for (name, (lat, lon)) in queries {
        let prefix = geohash::encode(lat, lon, PREFIX_LEN);
        // Own prefix, plus only those neighbours the circle can actually reach.
        let mut prefixes = vec![prefix.clone()];
        for n in geohash::neighbors(&prefix).unwrap() {
            let (clat, clon, err) = geohash::decode(&n).unwrap();
            if distance_m(lat, lon, clat, clon) - err <= query_radius {
                prefixes.push(n);
            }
        }

        // Which shards must be asked?
        let mut wanted: Vec<usize> = prefixes.iter().map(|p| shard_of(p)).collect();
        wanted.sort();
        wanted.dedup();

        let mut merged = Vec::new();
        for s in &wanted {
            merged.extend(shards[*s].radius(lat, lon, query_radius));
        }
        merged.sort_by(|a, b| a.distance_m.total_cmp(&b.distance_m).then(a.id.cmp(&b.id)));

        let truth = global.radius(lat, lon, query_radius);
        assert_eq!(
            merged.iter().map(|h| h.id).collect::<Vec<_>>(),
            truth.iter().map(|h| h.id).collect::<Vec<_>>(),
            "sharded answer must equal the global answer"
        );
        println!(
            "  {name:<22} prefix {prefix}  prefixes asked {}  shards {wanted:?}  -> {:>3} drivers (matches global index)",
            prefixes.len(),
            merged.len()
        );
    }
}

fn main() {
    run();
}
