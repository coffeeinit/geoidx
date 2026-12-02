//! Runs all five ride-hailing examples in one go.
#![allow(clippy::duplicate_mod)]
//!
//! Run: `cargo run --release --example all`

#[allow(dead_code)]
#[path = "airport_geofence.rs"]
mod airport_geofence;
#[allow(dead_code)]
#[path = "geohash_sharding.rs"]
mod geohash_sharding;
#[allow(dead_code)]
#[path = "ride_dispatch.rs"]
mod ride_dispatch;
#[allow(dead_code)]
#[path = "ride_pooling.rs"]
mod ride_pooling;
#[allow(dead_code)]
#[path = "surge_pricing.rs"]
mod surge_pricing;

fn main() {
    ride_dispatch::run();
    surge_pricing::run();
    airport_geofence::run();
    ride_pooling::run();
    geohash_sharding::run();
    println!("\nAll examples finished.");
}
