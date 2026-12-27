//! Point-in-polygon on the same microdegree grid as saved locations.
//! tools/map.py stores closed rings, including islands and interior holes.
pub fn contains(lat: i32, lon: i32) -> bool {
    if !(44_000_000..=52_500_000).contains(&lat) || !(22_000_000..=40_300_000).contains(&lon) {
        return false;
    }
    let mut bytes = include_bytes!("../assets/ukraine.bin").as_slice();
    let int = |b: &[u8]| i32::from_le_bytes(b[..4].try_into().unwrap());
    let mut inside = false;
    while !bytes.is_empty() {
        let count = int(bytes) as usize;
        let (ring, rest) = bytes[4..].split_at(count * 8);
        bytes = rest;
        let (mut ax, mut ay) = (int(ring), int(&ring[4..]));
        for vertex in ring[8..].as_chunks::<8>().0 {
            let (bx, by) = (int(vertex), int(&vertex[4..]));
            if lat >= ay.min(by) && lat <= ay.max(by) {
                let cross =
                    (bx - ax) as i64 * (lat - ay) as i64 - (lon - ax) as i64 * (by - ay) as i64;
                if cross == 0 && lon >= ax.min(bx) && lon <= ax.max(bx) {
                    return true;
                }
                if (ay > lat) != (by > lat) && (cross > 0) == (by > ay) {
                    inside = !inside;
                }
            }
            (ax, ay) = (bx, by);
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use crate::data::{CITIES, Location, Query};
    #[test]
    fn all_regions_and_foreign_enclaves() {
        for (name, lat, lon) in CITIES {
            assert!(Location::point(lat, lon).in_ukraine(), "{name}");
        }
        for (lat, lon) in [
            (47.01, 28.86),
            (51.21, 22.57),
            (51.7, 36.2),
            (52.1, 23.7),
            (47.65, 26.25),
            (48.99, 22.1),
            (46.0, 31.1),
            (44.5, 35.9),
            (0., 0.),
        ] {
            let place = Location::point(lat, lon);
            assert!(!place.in_ukraine(), "{lat} {lon}");
            let q = Query {
                comparison: Some(place),
                primary: Location::City(0),
                start: "2025-01-01".parse().unwrap(),
                end: "2025-01-07".parse().unwrap(),
            };
            assert!(
                q.build(|_, _| panic!("must reject before contacting NASA"))
                    .is_err()
            );
        }
    }
}
