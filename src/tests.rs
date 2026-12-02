//! Tests that go through the public API: brute-force equivalence, antimeridian, geohash vectors.

mod brute_force_equivalence {
    //! The index must agree with an O(n) brute-force scan, always.

    use crate::{distance_m, Hit, Index, Point, Precision};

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
        fn unit(&mut self) -> f64 {
            (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
        }
        fn range(&mut self, lo: f64, hi: f64) -> f64 {
            lo + (hi - lo) * self.unit()
        }
    }

    fn brute(points: &[Point], lat: f64, lon: f64) -> Vec<Hit> {
        let mut v: Vec<Hit> = points
            .iter()
            .map(|p| Hit {
                id: p.id,
                lat: p.lat,
                lon: p.lon,
                distance_m: distance_m(lat, lon, p.lat, p.lon),
            })
            .collect();
        v.sort_by(|a, b| a.distance_m.total_cmp(&b.distance_m).then(a.id.cmp(&b.id)));
        v
    }

    fn global_points(rng: &mut Rng, n: usize) -> Vec<Point> {
        (0..n as u64)
            .map(|i| Point::new(i, rng.range(-90.0, 90.0), rng.range(-180.0, 180.0)))
            .collect()
    }

    fn clustered_points(rng: &mut Rng, n: usize, lat: f64, lon: f64, spread: f64) -> Vec<Point> {
        (0..n as u64)
            .map(|i| {
                let la = (lat + rng.range(-spread, spread)).clamp(-90.0, 90.0);
                let mut lo = lon + rng.range(-spread, spread);
                if lo > 180.0 {
                    lo -= 360.0;
                }
                if lo < -180.0 {
                    lo += 360.0;
                }
                Point::new(i, la, lo)
            })
            .collect()
    }

    fn build(points: &[Point], p: Precision) -> Index {
        let mut idx = Index::new(p);
        for &pt in points {
            idx.insert(pt).unwrap();
        }
        idx
    }

    fn check(points: &[Point], idx: &Index, rng: &mut Rng, queries: usize, radii: &[f64]) {
        for _ in 0..queries {
            let (qlat, qlon) = if rng.unit() < 0.5 {
                let p = points[(rng.next_u64() % points.len() as u64) as usize];
                (
                    (p.lat + rng.range(-0.05, 0.05)).clamp(-90.0, 90.0),
                    (p.lon + rng.range(-0.05, 0.05)).clamp(-180.0, 180.0),
                )
            } else {
                (rng.range(-90.0, 90.0), rng.range(-180.0, 180.0))
            };
            let all = brute(points, qlat, qlon);

            for &r in radii {
                let want: Vec<u64> = all
                    .iter()
                    .take_while(|h| h.distance_m <= r)
                    .map(|h| h.id)
                    .collect();
                let got: Vec<u64> = idx.radius(qlat, qlon, r).iter().map(|h| h.id).collect();
                assert_eq!(got, want, "radius {r} m at ({qlat}, {qlon})");
            }

            for k in [1usize, 5, 20] {
                let want: Vec<u64> = all.iter().take(k).map(|h| h.id).collect();
                let got: Vec<u64> = idx.nearest(qlat, qlon, k).iter().map(|h| h.id).collect();
                assert_eq!(got, want, "nearest {k} at ({qlat}, {qlon})");
            }
        }
    }

    #[test]
    fn global_cloud_all_precisions() {
        let mut rng = Rng(0x9E3779B97F4A7C15);
        let points = global_points(&mut rng, 3_000);
        for p in [
            Precision::P2,
            Precision::P4,
            Precision::P6,
            Precision::P8,
            Precision::P12,
        ] {
            let idx = build(&points, p);
            check(
                &points,
                &idx,
                &mut rng,
                40,
                &[500.0, 50_000.0, 2_000_000.0, 30_000_000.0],
            );
        }
    }

    #[test]
    fn dense_cluster_exercises_ring_expansion() {
        let mut rng = Rng(0xDEADBEEFCAFEF00D);
        let points = clustered_points(&mut rng, 5_000, 12.97, 77.59, 0.5);
        for p in [Precision::P5, Precision::P6, Precision::P7] {
            let idx = build(&points, p);
            check(&points, &idx, &mut rng, 60, &[100.0, 2_000.0, 20_000.0]);
        }
    }

    #[test]
    fn cluster_on_the_antimeridian() {
        let mut rng = Rng(0x1234_5678_9ABC_DEF1);
        let points = clustered_points(&mut rng, 4_000, 0.0, 179.9, 0.6);
        for p in [Precision::P4, Precision::P6] {
            let idx = build(&points, p);
            check(&points, &idx, &mut rng, 60, &[1_000.0, 30_000.0, 100_000.0]);
        }
    }

    #[test]
    fn cluster_near_the_pole() {
        let mut rng = Rng(0x0F0F_1234_ABCD_9876);
        let points = clustered_points(&mut rng, 3_000, 89.5, 10.0, 0.45);
        for p in [Precision::P5, Precision::P7] {
            let idx = build(&points, p);
            check(&points, &idx, &mut rng, 40, &[500.0, 10_000.0, 200_000.0]);
        }
    }

    #[test]
    fn removals_stay_consistent() {
        let mut rng = Rng(0xABCD_EF01_2345_6789);
        let mut points = clustered_points(&mut rng, 2_000, 28.6, 77.2, 0.3);
        let mut idx = build(&points, Precision::P7);
        for id in (0..2_000u64).step_by(3) {
            assert!(idx.remove(id).is_some());
        }
        points.retain(|p| p.id % 3 != 0);
        assert_eq!(idx.len(), points.len());
        check(&points, &idx, &mut rng, 40, &[1_000.0, 10_000.0]);
    }
}

mod antimeridian {
    use crate::{Index, Point, Precision};

    #[test]
    fn radius_finds_points_on_both_sides() {
        let mut idx = Index::new(Precision::P6);
        idx.insert(Point::new(1, 0.0, 179.95)).unwrap();
        idx.insert(Point::new(2, 0.0, -179.95)).unwrap();
        idx.insert(Point::new(3, 0.0, 170.0)).unwrap();
        let ids: Vec<u64> = idx
            .radius(0.0, 179.99, 20_000.0)
            .iter()
            .map(|h| h.id)
            .collect();
        assert_eq!(ids, vec![1, 2]);
    }

    #[test]
    fn nearest_crosses_the_antimeridian() {
        let mut idx = Index::new(Precision::P6);
        idx.insert(Point::new(1, 10.0, -179.99)).unwrap();
        idx.insert(Point::new(2, 10.0, 170.0)).unwrap();
        let hit = idx.nearest(10.0, 179.99, 1);
        assert_eq!(hit[0].id, 1);
    }

    #[test]
    fn exact_edges_are_valid() {
        let mut idx = Index::new(Precision::P8);
        idx.insert(Point::new(1, 90.0, 180.0)).unwrap();
        idx.insert(Point::new(2, -90.0, -180.0)).unwrap();
        assert_eq!(idx.radius(90.0, 0.0, 1_000.0).len(), 1);
        assert_eq!(idx.nearest(-90.0, 0.0, 1)[0].id, 2);
    }
}

mod golden_geohash {
    use crate::geohash;

    #[test]
    fn published_reference_vectors() {
        assert_eq!(geohash::encode(42.6, -5.6, 5), "ezs42");
        assert_eq!(geohash::encode(57.64911, 10.40744, 11), "u4pruydqqvj");
        assert_eq!(geohash::encode(0.0, 0.0, 4), "s000");
    }

    #[test]
    fn encode_then_decode_stays_inside_the_cell() {
        let (lat, lon, err) = geohash::decode(&geohash::encode(-33.8688, 151.2093, 8)).unwrap();
        assert!(crate::distance_m(lat, lon, -33.8688, 151.2093) <= err);
    }

    #[test]
    fn common_prefix_means_containment() {
        let long = geohash::encode(12.9716, 77.5946, 9);
        let short = geohash::encode(12.9716, 77.5946, 5);
        assert!(long.starts_with(&short));
    }
}
