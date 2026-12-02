//! 3. Airport geofence: FIFO driver queue + pickup-point snapping.
//!
//! * `radius` as a geofence: who is inside the airport staging lot?
//! * first-in first-out dispatch among the drivers inside the fence
//! * `nearest(.., 1)` to snap a rider to the closest designated pickup spot
//!
//! Run: `cargo run --example airport_geofence`

use std::collections::HashMap;

use geoidx::{Index, Point, Precision};

#[path = "common/mod.rs"]
mod common;
use common::{banner, scatter, Rng};

pub fn run() {
    banner("3. AIRPORT GEOFENCE: staging-lot queue + pickup-point snapping");

    let lot = (13.2050, 77.7080); // demo staging lot near BLR airport
    let lot_radius_m = 1_500.0;
    let mut rng = Rng::new(2026);

    // 400 drivers around the airport; arrival time = minutes since midnight.
    let mut drivers = Index::new(Precision::P7);
    let mut arrived_at: HashMap<u64, u32> = HashMap::new();
    for id in 1..=400u64 {
        let (lat, lon) = scatter(&mut rng, lot, 6_000.0);
        drivers.insert(Point::new(id, lat, lon)).unwrap();
        arrived_at.insert(id, 6 * 60 + rng.below(240) as u32);
    }

    // --- geofence -------------------------------------------------------
    let inside = drivers.radius(lot.0, lot.1, lot_radius_m);
    println!(
        "{} of {} drivers are inside the {:.0} m staging lot",
        inside.len(),
        drivers.len(),
        lot_radius_m
    );

    // Queue order = who arrived first, not who is closest.
    let mut queue: Vec<_> = inside.iter().map(|h| (arrived_at[&h.id], h.id)).collect();
    queue.sort();
    println!("\nFirst 5 in the queue (earliest arrival gets the next ride):");
    for (pos, (minute, id)) in queue.iter().take(5).enumerate() {
        println!(
            "  #{}  driver {:>3}  arrived {:02}:{:02}",
            pos + 1,
            id,
            minute / 60,
            minute % 60
        );
    }

    // Dispatch 3 airport pickups FIFO; dispatched drivers leave the index.
    println!("\nDispatching 3 airport rides FIFO:");
    for ride in 1..=3 {
        if queue.is_empty() {
            break;
        }
        let (_, id) = queue.remove(0);
        drivers.remove(id);
        println!("  ride {ride} -> driver {id}");
    }
    println!(
        "{} drivers left in the lot",
        drivers.radius(lot.0, lot.1, lot_radius_m).len()
    );

    // --- pickup point snapping -----------------------------------------
    let spots: [(u64, &str, f64, f64); 5] = [
        (1, "Terminal 1 - Gate A", 13.1989, 77.7068),
        (2, "Terminal 1 - Gate C", 13.1996, 77.7059),
        (3, "Terminal 2 - Arrivals", 13.1974, 77.7068),
        (4, "Cab Zone - Level 0", 13.2008, 77.7085),
        (5, "Short-term Parking", 13.2021, 77.7041),
    ];
    let mut pickup = Index::new(Precision::P9); // ~5 m cells
    let mut names: HashMap<u64, &str> = HashMap::new();
    for (id, name, lat, lon) in spots {
        pickup.insert(Point::new(id, lat, lon)).unwrap();
        names.insert(id, name);
    }

    println!("\nSnapping riders to the nearest pickup point:");
    for (who, lat, lon) in [
        ("Rider walking out of baggage hall", 13.1978, 77.7062),
        ("Rider at the parking lift", 13.2025, 77.7038),
        ("Rider on the arrivals ramp", 13.2003, 77.7075),
    ] {
        let best = pickup.nearest(lat, lon, 1)[0];
        println!(
            "  {who:<34} -> {} ({:.0} m walk)",
            names[&best.id], best.distance_m
        );
    }
}

fn main() {
    run();
}
