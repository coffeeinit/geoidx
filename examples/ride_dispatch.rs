//! 1. Ride dispatch (Uber / Ola / Lyft style).
//!
//! * keep only AVAILABLE drivers in the index
//! * `nearest` for the best 3 candidates, ranked by ETA
//! * expanding-radius search when the area is thin
//! * live driver pings: re-inserting an id moves the point in O(1)
//!
//! Run: `cargo run --example ride_dispatch`

use std::collections::HashMap;
use std::time::Instant;

use geoidx::{Index, Point, Precision};

#[path = "common/mod.rs"]
mod common;
use common::{banner, eta_min, offset, scatter, Rng, BENGALURU};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Status {
    Available,
    OnTrip,
}

pub fn run() {
    banner("1. RIDE DISPATCH: nearest drivers, expanding search, live pings");

    let mut rng = Rng::new(42);
    // P7 cells are ~150 m, a good fit for city-scale dispatch.
    let mut idx = Index::new(Precision::P7);
    let mut status: HashMap<u64, Status> = HashMap::new();

    for id in 1..=2_000u64 {
        let (lat, lon) = scatter(&mut rng, BENGALURU, 8_000.0);
        idx.insert(Point::new(id, lat, lon)).unwrap();
        status.insert(id, Status::Available);
    }
    println!("{} available drivers within 8 km of MG Road", idx.len());

    // --- A. one rider, show the 3 best candidates -------------------------
    let rider = (12.9352, 77.6245); // Koramangala
    println!("\nRider at Koramangala, 3 nearest drivers:");
    for h in idx.nearest(rider.0, rider.1, 3) {
        println!(
            "  driver {:>4}  {:>6.0} m away  ETA {:.1} min",
            h.id,
            h.distance_m,
            eta_min(h.distance_m, 22.0)
        );
    }

    // --- B. dispatch loop with expanding radius ---------------------------
    println!("\nDispatching 6 riders (radius ladder 500 m -> 1 km -> 2 km -> 5 km):");
    let riders = [
        ("Koramangala", (12.9352, 77.6245)),
        ("Indiranagar", (12.9784, 77.6408)),
        ("Majestic", (12.9767, 77.5713)),
        ("City edge (south)", (12.9005, 77.6150)),
        ("Hebbal", (13.0358, 77.5970)),
        ("Remote farmland", (13.30, 77.20)), // far outside the driver area
    ];
    for (name, (lat, lon)) in riders {
        let mut chosen = None;
        for radius in [500.0, 1_000.0, 2_000.0, 5_000.0] {
            let hits = idx.radius(lat, lon, radius);
            if let Some(best) = hits.first() {
                chosen = Some((radius, hits.len(), *best));
                break;
            }
        }
        match chosen {
            Some((radius, found, best)) => {
                // Assigned: take the driver out of the available pool.
                idx.remove(best.id);
                status.insert(best.id, Status::OnTrip);
                println!(
                    "  {name:<18} -> driver {:>4} at {:>5.0} m (found {found} within {radius:.0} m, ETA {:.1} min)",
                    best.id,
                    best.distance_m,
                    eta_min(best.distance_m, 22.0)
                );
            }
            None => println!("  {name:<18} -> no driver within 5 km, show 'try again' / surge"),
        }
    }
    let on_trip = status.values().filter(|s| **s == Status::OnTrip).count();
    println!("{on_trip} drivers on trip, {} still available", idx.len());

    // --- C. live pings -----------------------------------------------------
    println!("\nDriver 7 sends 5 GPS pings heading north (100 m apart):");
    let d7 = idx.nearest(BENGALURU.0, BENGALURU.1, idx.len());
    let start = d7.iter().find(|h| h.id == 7).copied();
    if let Some(h) = start {
        let (mut lat, mut lon) = (h.lat, h.lon);
        for i in 1..=5 {
            (lat, lon) = offset(lat, lon, 100.0, 0.0);
            idx.insert(Point::new(7, lat, lon)).unwrap(); // same id = move
            println!(
                "  ping {i}: ({lat:.5}, {lon:.5})  index size still {}",
                idx.len()
            );
        }
    } else {
        println!("  (driver 7 was already assigned)");
    }

    // --- D. throughput -----------------------------------------------------
    let ids: Vec<u64> = (1..=2_000u64).filter(|id| idx.contains(*id)).collect();
    let pings = 200_000u64;
    let t = Instant::now();
    for n in 0..pings {
        let id = ids[(n as usize) % ids.len()];
        let (lat, lon) = scatter(&mut rng, BENGALURU, 8_000.0);
        idx.insert(Point::new(id, lat, lon)).unwrap();
    }
    let secs = t.elapsed().as_secs_f64();
    println!(
        "\nThroughput: {pings} location updates in {:.2} s ({:.0} updates/s)",
        secs,
        pings as f64 / secs
    );
}

fn main() {
    run();
}
