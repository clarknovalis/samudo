// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later OR MIT OR Apache-2.0

//! The account's location (ADR 0158 §1): two decimals, within range.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests may unwrap")]

use samu_api::Location;
use serde_json::json;

#[test]
fn a_location_keeps_two_decimals() {
    let read: Location =
        serde_json::from_value(json!({"latitude": 52.516_74, "longitude": 13.404_95})).unwrap();
    assert_eq!(
        serde_json::to_value(read).unwrap(),
        json!({"latitude": 52.52, "longitude": 13.4})
    );
    assert_eq!(read, Location::new(52.52, 13.40).unwrap());
    assert_eq!(read.to_string(), "52.52,13.40");
}

#[test]
fn a_location_is_within_range() {
    for (lat, lon) in [(90.5, 0.0), (-91.0, 0.0), (0.0, 180.01), (0.0, -200.0)] {
        assert_eq!(Location::new(lat, lon), None, "{lat},{lon}");
        assert!(
            serde_json::from_value::<Location>(json!({"latitude": lat, "longitude": lon}))
                .is_err()
        );
    }
    assert_eq!(Location::new(f64::NAN, 0.0), None);
    assert!(Location::new(-90.0, 180.0).is_some());
}

#[test]
fn a_location_parses_from_text() {
    assert_eq!(
        "52.52, 13.4".parse::<Location>().unwrap(),
        Location::new(52.52, 13.4).unwrap()
    );
    assert_eq!(
        "-33.87,151.21".parse::<Location>().unwrap().to_string(),
        "-33.87,151.21"
    );
    for bad in ["52.52", "north,13", "95,13", ""] {
        assert!(bad.parse::<Location>().is_err(), "{bad}");
    }
}
