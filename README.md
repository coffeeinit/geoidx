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

# geoidx

Hand-written geospatial index in pure Rust. Own geohash + grid algorithm.
No H3, no S2, no C dependencies. Give it points, ask for the **nearest N** or
everything **within a radius**. Results are exact and sorted by distance.

```sh
cargo add geoidx
```

MSRV 1.75. Zero dependencies (optional `serde` feature). No `unsafe`.

## Quick start

```rust
use geoidx::{Index, Point, Precision};

fn main() {
    let mut idx = Index::new(Precision::P6); // cells about 1.2 km x 0.6 km

    idx.insert(Point::new(1, 12.9716, 77.5946)).unwrap(); // Bengaluru
    idx.insert(Point::new(2, 19.0760, 72.8777)).unwrap(); // Mumbai
    idx.insert(Point::new(3, 28.6139, 77.2090)).unwrap(); // Delhi

    // everything within 50 km, nearest first (distance in meters)
    for hit in idx.radius(12.9716, 77.5946, 50_000.0) {
        println!("id {} is {:.0} m away", hit.id, hit.distance_m);
    }

    // the 3 nearest points
    let nearest = idx.nearest(28.6139, 77.2090, 3);
    assert_eq!(nearest[0].id, 3);

    idx.remove(2); // delete by id
}
```

Geohash strings work on their own too:

```rust
use geoidx::geohash;

let h = geohash::encode(12.9716, 77.5946, 9);          // "tdr1v9qtj"
let (lat, lon, err_m) = geohash::decode(&h).unwrap();  // cell center + error in meters
let around = geohash::neighbors(&h).unwrap();          // up to 8 adjacent cells
```

## Examples (ride-hailing patterns)

Five runnable examples show how Uber / Ola / Lyft-style systems use the crate.
This is a library crate, so use `--example` (plain `cargo run` has no binary to start):

```sh
cargo run --release --example all              # run all five
cargo run --example ride_dispatch              # nearest drivers, expanding radius, live pings
cargo run --example surge_pricing              # demand/supply heatmap with Grid + k_ring
cargo run --example airport_geofence           # staging-lot queue + pickup-point snapping
cargo run --example ride_pooling               # group nearby riders into shared cars
cargo run --example geohash_sharding           # shard drivers by geohash prefix, query neighbours
```

## Covering a box with cells

Index shapes by the cells they touch (this is what the `geofence` crate uses):

```rust
use geoidx::{Grid, Precision};

let grid = Grid::new(Precision::P6);
let n = grid.bbox_cell_count(12.90, 13.00, 77.55, 77.65);     // how many, without allocating
let cells = grid.cells_in_bbox(12.90, 13.00, 77.55, 77.65);   // the cell ids
assert_eq!(cells.len() as u64, n);
```

A box must not cross the antimeridian; split it in two and call once per half.

## Which precision?

`Precision::P1` to `P12` is the length of a geohash string.

| Precision | Cell size (equator) |
|---|---|
| P4 | 39 km x 20 km |
| P5 | 4.9 km x 4.9 km |
| P6 | 1.2 km x 610 m |
| P7 | 153 m x 153 m |
| P8 | 38 m x 19 m |
| P9 | 4.8 m x 4.8 m |

Pick the finest precision whose cell is still about as big as your usual query
radius. `Precision::for_radius_m(2_000.0)` does that for you. A wrong choice only
makes queries slower, never wrong.

## API

| Item | What it does |
|---|---|
| `Index::new(precision)` | Empty in-memory index. |
| `idx.insert(Point)` | Add a point. Bad lat/lon returns an error. Same id again moves it. |
| `idx.remove(id)` | Remove a point, returns it. |
| `idx.radius(lat, lon, meters)` | All points within the radius, nearest first. |
| `idx.nearest(lat, lon, k)` | The k closest points, nearest first. |
| `idx.len()`, `is_empty()`, `contains(id)` | Basics. |
| `Hit { id, lat, lon, distance_m }` | A search result. |
| `geohash::encode / decode / neighbors` | Standard geohash functions. |
| `Grid::new(p)` | Cell math only: `cell_of`, `bounds`, `ring`, `k_ring`, `neighbors`. |
| `CellStore` trait | Plug in your own storage instead of the default `HashMapStore`. |

## How it works

- A cell is a geohash cell: `x = floor((lon + 180) / width)`, `y = floor((lat + 90) / height)`,
  stored as one `u64` (`x << 32 | y`). The same numbers interleaved give the geohash string.
- **radius**: find the cells covering the circle (handles the antimeridian and the poles),
  look only at points in those cells, keep the ones within the distance (Haversine).
- **nearest**: look at the query's cell, then ring after ring of cells around it. Stop as soon
  as the k-th best point is closer than anything in the next ring could be.
- If a search would visit more cells than the index has, it just scans the points instead.

## Source layout

```
Cargo.toml
src/
  lib.rs        public exports and the crate docs
  types.rs      Point, Hit, InsertError, DecodeError
  haversine.rs  distance in meters
  grid.rs       Precision and Grid (cell math, rings)
  geohash.rs    encode, decode, neighbors
  store.rs      CellStore trait and the default HashMapStore
  index.rs      Index: insert, remove, radius, nearest
  tests.rs      brute-force comparison, antimeridian, geohash vectors
  bench.rs      benchmark (cargo bench)
```

## Test and benchmark

```sh
cargo test                    # unit tests + comparison against a brute-force scan
cargo test --features serde
cargo bench                   # insert / radius / nearest timings on 1M random points
GEOIDX_BENCH_N=200000 GEOIDX_BENCH_QUERIES=5000 cargo bench   # smaller and faster
```

### Benchmark results

Measured with `cargo bench` on the author's Linux machine, 1,000,000 random points
spread over the whole planet at `Precision::P6` (a very sparse case), single thread:

| Operation | p50 | p99 |
|---|---|---|
| `insert` | 296 ns | 2.68 us |
| `radius(1 km)` | 1.11 us | 25.72 us |
| `nearest(k=10)` | 1.17 ms | 17.49 ms |
| `radius(100 km)` | 4.55 ms | 331 ms |

`nearest` is slower here because 1M points over a whole planet are very far apart
(the 10th nearest is tens of km away, through thousands of empty cells), and the
p99 comes from queries near the poles, where cells are narrow. For dense local data,
pick a finer precision: `cargo bench` also runs a city-sized scenario.
Your numbers will differ with your hardware.

## Publish to crates.io

```sh
cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
cargo login <your crates.io token>
cargo publish --dry-run      # shows what will be uploaded
cargo publish                # cannot be undone, only yanked
```

## Why not H3 or S2?

Geohash works everywhere (Redis, Elasticsearch, any ordered key-value store) and
needs no big geometry library. Its weak spots are cells that get narrow near the
poles and a few jumps between neighbouring cells. Search stays exact anyway.
If you need hexagons or S2 cell geometry, use `h3o` or `s2` instead.

## Roadmap

- [x] Geohash encode, decode, neighbours
- [x] Insert, remove, radius, nearest, antimeridian and pole handling
- [x] Pluggable storage (`CellStore`), `k_ring`
- [x] Benchmark
- [ ] `serde` support for saving a whole `Index`
- [ ] `no_std + alloc`
- [ ] Polygon and bounding-box filters

## License

MIT, see [LICENSE](LICENSE).
