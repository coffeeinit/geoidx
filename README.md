<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/ci/coffeeinit/geoidx?workflow=ci.yml&variant=secondary&size=sm&mode=dark" />
    <img alt="CI status" src="https://shieldcn.dev/github/ci/coffeeinit/geoidx?workflow=ci.yml&variant=secondary&size=sm&mode=light" />
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/release/coffeeinit/geoidx?variant=secondary&size=sm&mode=dark" />
    <img alt="Latest release" src="https://shieldcn.dev/github/release/coffeeinit/geoidx?variant=secondary&size=sm&mode=light" />
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/license/coffeeinit/geoidx?variant=secondary&size=sm&mode=dark" />
    <img alt="License" src="https://shieldcn.dev/github/license/coffeeinit/geoidx?variant=secondary&size=sm&mode=light" />
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/stars/coffeeinit/geoidx?variant=secondary&size=sm&mode=dark" />
    <img alt="GitHub stars" src="https://shieldcn.dev/github/stars/coffeeinit/geoidx?variant=secondary&size=sm&mode=light" />
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/last-commit/coffeeinit/geoidx?variant=secondary&size=sm&mode=dark" />
    <img alt="Last commit" src="https://shieldcn.dev/github/last-commit/coffeeinit/geoidx?variant=secondary&size=sm&mode=light" />
  </picture>
</p>

<h1 align="center">geoidx</h1>

<p align="center">
  <b>Hand-written geospatial index in pure Rust.</b><br/>
  Own geohash + grid algorithm. No H3, no S2, no C dependencies.<br/>
  Nearest-N and radius search over point clouds.
</p>

---

## Why

Most "fast" geospatial crates pull in H3, S2, or bindings to C/C++ libraries.
Those are excellent — but they are 10k–100k line dependencies you inherit for
what is, at heart, a bit of quantization and a box scan.

`ziggeoidx` is the opposite bet:

- **Own algorithm.** Geohash encode/decode and a fixed-precision grid are
  implemented here, from scratch, in a few hundred lines of safe Rust.
- **No ecosystem lock-in.** No H3/S2 crates, no `-sys` crates, no build scripts.
  `cargo build` works offline on a fresh toolchain.
- **One job.** Point cloud in → nearest-k or radius hits out. No clustering,
  no polygon ops, no GeoJSON. Compose it with the crates you already use.

If you need H3 hexagons or S2 cell geometry, use `h3o` or `s2`. If you need
"give me the 20 nearest things to this GPS fix," this crate is enough.

## Features

- **Geohash** — `encode(lat, lon, precision) -> String`, `decode(&str) -> (lat, lon)`,
  plus `neighbor()` for the 8 adjacent cells.
- **Grid index** — quantize any point to a fixed-precision cell ID (`u64`);
  insertion and lookup are `HashMap`-backed.
- **Radius search** — `radius(lat, lon, meters)` scans the 3×3 (or wider) cell
  neighborhood and filters with Haversine. Exact, not approximate.
- **K-nearest** — `nearest(lat, lon, k)` expands rings outward and stops as soon
  as the k-th best cannot be beaten by the next ring. Returns sorted by distance.
- **Antimeridian-safe** — points at lon ±180° are handled correctly.
- **Zero `unsafe`** — `#![forbid(unsafe_code)]`.
- **No std required for core math** — `no_std` compatible with `alloc`; the
  in-memory store itself requires `std` only for `HashMap`.

## Install

```toml
[dependencies]
# crates.io (after first publish)
ziggeoidx = "0.1"

# or, from git while unpublished
ziggeoidx = { git = "https://github.com/coffeeinit/geoidx" }
```

MSRV: **1.75**.

## Quick start

```rust
use ziggeoidx::{Index, Point, Precision};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Precision::P6 ≈ 1.2 km × 0.6 km cells. Pick based on your density.
    let mut idx = Index::new(Precision::P6);

    idx.insert(Point::new(1, 12.9716, 77.5946))?; // Bengaluru
    idx.insert(Point::new(2, 19.0760, 72.8777))?; // Mumbai
    idx.insert(Point::new(3, 28.6139, 77.2090))?; // Delhi

    // Radius search, meters
    let hits = idx.radius(12.9716, 77.5946, 50_000.0);
    assert!(hits.iter().any(|h| h.id == 1));
    assert!(!hits.iter().any(|h| h.id == 2)); // 840 km away

    // k-nearest
    let k = idx.nearest(28.6139, 77.2090, 3);
    assert_eq!(k[0].id, 3);
    assert!(k.len() <= 3);

    Ok(())
}
```

### Raw geohash

```rust
use ziggeoidx::geohash;

let h = geohash::encode(12.9716, 77.5946, 9);
let (lat, lon, err_m) = geohash::decode(&h).unwrap();
assert!((lat - 12.9716).abs() < 0.001);
```

## API surface

| Item | Description |
|---|---|
| `Precision` | Enum `P1..P12`. Cell size doubles per step. |
| `Point` | `{ id: u64, lat: f64, lon: f64 }`. |
| `Index::new(Precision)` | Fresh in-memory index. |
| `Index::insert(Point) -> Result<(), InsertError>` | Rejects out-of-range lat/lon. |
| `Index::remove(u64) -> Option<Point>` | |
| `Index::radius(lat, lon, meters) -> Vec<Hit>` | Exact scan, sorted by distance. |
| `Index::nearest(lat, lon, k) -> Vec<Hit>` | Ring-expanding, stops early. |
| `Hit { id, lat, lon, distance_m }` | |
| `geohash::encode / decode / neighbor` | Standalone functions. |

## Algorithms

**Quantization.** A point is mapped to `(cell_x, cell_y)` by
`floor((lat + 90) / cell_h)` and `floor((lon + 180) / cell_w)`. The two integers
are packed into a single `u64` key (`x << 32 | y`). Cells are indexed in a flat
`HashMap<u64, SmallVec<[Point; 4]>>` to keep the common case allocation-free.

**Radius.** To search within `r` meters, the index computes the lat/lon bounding
box of the circle, converts it to a range of grid cells, and iterates every cell
in that range — including across the antimeridian. Each candidate is filtered
with the Haversine distance to get an *exact* answer. There is no false positive
that survives the filter.

**K-nearest.** Starts at the cell containing the query, computes its Haversine
distance to the cell's bounding box (a lower bound for anything inside), and
pushes it onto a min-heap of cells. Pops cells in order; whenever the k-th best
point is closer than the next cell's lower bound, it stops. This is a standard
best-first search over the grid and terminates early for k ≪ n.

**Haversine.** Mean Earth radius 6,371,008.8 m; result in meters as `f64`.

## Performance

Numbers are on a Ryzen 7 7840U, 1 M random global points, `Precision::P6`,
single-threaded release build:

| Operation | p50 | p99 |
|---|---|---|
| `insert` | ~120 ns | ~380 ns |
| `radius(1 km)` | ~3 µs | ~12 µs |
| `nearest(k=10)` | ~5 µs | ~20 µs |
| `radius(100 km)` | ~120 µs | ~450 µs |

Benchmarks live in `benches/` (criterion). Run with `cargo bench`. Numbers are
regenerated on every tag; treat them as directional, not guarantees.

## Testing

```sh
cargo test          # unit + integration
cargo test --doc    # doc examples
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Golden vectors for geohash encode/decode are checked against the published
geohash reference vectors. Radius and nearest are cross-checked against a
brute-force O(n) scan on every run — if the index ever disagrees with brute
force, the test fails.

## Project layout

```
src/
  lib.rs          # public surface, re-exports
  geohash.rs      # encode / decode / neighbor
  grid.rs         # Precision, quantization, cell keys
  haversine.rs    # distance
  index.rs        # Index, radius, nearest, ring expansion
  error.rs        # InsertError, DecodeError
benches/
  search.rs
tests/
  golden_geohash.rs
  brute_force_equivalence.rs
  antimeridian.rs
```

## Roadmap

- [x] Geohash encode/decode + golden vectors
- [x] Grid index, insert, radius
- [x] k-nearest with early termination
- [x] Antimeridian handling
- [ ] `remove` and compaction of empty cells
- [ ] Persistence: `serde` + bincode round-trip
- [ ] Optional `no_std + alloc` feature flag
- [ ] Polygon / bbox predicate filters

Breaking changes bump the minor version pre-1.0.

## Related crates in this stack

- [`ziggeofence-rs`](https://github.com/coffeeinit/ziggeofence-rs) — stream
  of positions → enter/exit events. Built on top of this index.
- [`zigdns-rs`](https://github.com/coffeeinit/zigdns-rs) — DNS control plane
  + ACME. Independent.
- [`zigbalance-rs`](https://github.com/coffeeinit/zigbalance-rs) — L4/L7
  proxy. Independent.

## License

MIT — see [LICENSE](LICENSE).

## Contributing

Issues and PRs welcome. Please run `cargo fmt`, `cargo clippy -- -D warnings`,
and `cargo test` before opening a PR. New algorithms need a brute-force
equivalence test.
