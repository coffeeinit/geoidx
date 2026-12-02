//! Dependency-free benchmark. Run with:
//!
//! ```sh
//! cargo bench
//! GEOIDX_BENCH_N=200000 GEOIDX_BENCH_QUERIES=5000 cargo bench   # smaller / faster
//! ```
//!
//! Scenario 1 indexes random points over the whole planet (very sparse, `Precision::P6`).
//! Scenario 2 packs the same number of points into one city-sized box (`Precision::P7`),
//! which is closer to real delivery or ride-hailing data. Each insert and each query is
//! timed on its own and p50 / p99 are printed as markdown tables.
//! Timer overhead (roughly 20-50 ns per sample) is included, so treat numbers as
//! directional.

use std::env;
use std::hint::black_box;
use std::time::Instant;

use geoidx::{Index, Point, Precision};

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * ((self.next_u64() >> 11) as f64 / (1u64 << 53) as f64)
    }
}

struct Row {
    name: String,
    samples: usize,
    p50: u64,
    p99: u64,
}

fn env_usize(name: &str, default: usize) -> usize {
    env::var(name)
        .ok()
        .and_then(|v| v.replace('_', "").parse().ok())
        .unwrap_or(default)
}

fn summarize(name: &str, mut ns: Vec<u64>) -> Row {
    ns.sort_unstable();
    let last = ns.len() - 1;
    Row {
        name: name.to_string(),
        samples: ns.len(),
        p50: ns[last / 2],
        p99: ns[(ns.len() * 99 / 100).min(last)],
    }
}

fn fmt_ns(ns: u64) -> String {
    if ns >= 1_000_000 {
        format!("{:.2} ms", ns as f64 / 1e6)
    } else if ns >= 1_000 {
        format!("{:.2} us", ns as f64 / 1e3)
    } else {
        format!("{ns} ns")
    }
}

fn run<F: FnMut(f64, f64) -> usize>(name: &str, queries: &[(f64, f64)], mut f: F) -> Row {
    for &(lat, lon) in queries.iter().take(200) {
        black_box(f(lat, lon)); // warm-up
    }
    let mut samples = Vec::with_capacity(queries.len());
    for &(lat, lon) in queries {
        let t = Instant::now();
        let hits = f(lat, lon);
        black_box(hits);
        samples.push(t.elapsed().as_nanos() as u64);
    }
    summarize(name, samples)
}

fn main() {
    let n = env_usize("GEOIDX_BENCH_N", 1_000_000);
    let q = env_usize("GEOIDX_BENCH_QUERIES", 20_000).max(1);
    let q_heavy = (q / 10).max(1);

    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let points: Vec<Point> = (0..n as u64)
        .map(|i| Point::new(i, rng.range(-90.0, 90.0), rng.range(-180.0, 180.0)))
        .collect();
    let queries: Vec<(f64, f64)> = (0..q)
        .map(|_| (rng.range(-90.0, 90.0), rng.range(-180.0, 180.0)))
        .collect();

    println!("geoidx benchmark: {n} random global points, Precision::P6, single thread");
    println!("queries per row: {q} ({q_heavy} for the 100 km radius)\n");

    let mut rows = Vec::new();

    let mut idx = Index::new(Precision::P6);
    let mut insert_ns = Vec::with_capacity(n.max(1));
    for p in &points {
        let t = Instant::now();
        idx.insert(black_box(*p)).unwrap();
        insert_ns.push(t.elapsed().as_nanos() as u64);
    }
    if !insert_ns.is_empty() {
        rows.push(summarize("insert", insert_ns));
    }

    rows.push(run("radius(1 km)", &queries, |lat, lon| {
        idx.radius(lat, lon, 1_000.0).len()
    }));
    rows.push(run("nearest(k=10)", &queries, |lat, lon| {
        idx.nearest(lat, lon, 10).len()
    }));
    rows.push(run("radius(100 km)", &queries[..q_heavy], |lat, lon| {
        idx.radius(lat, lon, 100_000.0).len()
    }));

    println!("Scenario 1: {n} points scattered over the whole planet (very sparse), P6");
    print_table(&rows);

    // Scenario 2: the same number of points packed into a city-sized box (~55 km wide),
    // which is what delivery / ride-hailing style data looks like. P7 cells are ~150 m.
    let (lat_lo, lat_hi, lon_lo, lon_hi) = (12.7, 13.2, 77.35, 77.85);
    let mut city = Index::new(Precision::P7);
    for i in 0..n as u64 {
        city.insert(Point::new(
            i,
            rng.range(lat_lo, lat_hi),
            rng.range(lon_lo, lon_hi),
        ))
        .unwrap();
    }
    let city_queries: Vec<(f64, f64)> = (0..q)
        .map(|_| (rng.range(lat_lo, lat_hi), rng.range(lon_lo, lon_hi)))
        .collect();

    let rows = vec![
        run("radius(500 m)", &city_queries, |lat, lon| {
            city.radius(lat, lon, 500.0).len()
        }),
        run("nearest(k=10)", &city_queries, |lat, lon| {
            city.nearest(lat, lon, 10).len()
        }),
        run("radius(2 km)", &city_queries[..q_heavy], |lat, lon| {
            city.radius(lat, lon, 2_000.0).len()
        }),
    ];
    println!("\nScenario 2: {n} points inside one city-sized box, P7");
    print_table(&rows);
}

fn print_table(rows: &[Row]) {
    println!("| Operation | samples | p50 | p99 |");
    println!("|---|---|---|---|");
    for r in rows {
        println!(
            "| `{}` | {} | {} | {} |",
            r.name,
            r.samples,
            fmt_ns(r.p50),
            fmt_ns(r.p99)
        );
    }
}
