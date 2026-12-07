// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The sun on a local day at a place (ADR 0158 §2): civil dawn, sunrise,
//! sunset and civil dusk.
//!
//! The arithmetic is the NOAA's solar calculator (after Meeus,
//! *Astronomical Algorithms*): the sun's declination and the equation of
//! time from the Julian century, the hour angle at which the sun's centre
//! stands at a zenith angle. Sunrise and sunset take the zenith 90.833°,
//! the upper limb at the horizon with refraction; dawn and dusk 96°, the
//! centre 6° below. Each instant is computed once at the day's solar noon
//! and once more at its own first estimate, which keeps it within a minute
//! of the published tables.
//!
//! The day is the local date in the account's zone; its events lie around
//! the solar noon nearest that date's local noon. Dusk may therefore fall
//! after local midnight, in a summer far north.

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use samu_api::{Location, Polar, SunDay};

/// The zenith angle of sunrise and sunset: 90° plus 50′ of refraction and
/// the sun's half diameter, as the NOAA uses.
const HORIZON: f64 = 90.833;
/// The zenith angle at the end of civil twilight.
const CIVIL: f64 = 96.0;

/// The sun on `date` at `location`, read in `zone`.
#[must_use]
pub fn day(date: Date, location: Location, zone: &TimeZone) -> SunDay {
    let latitude = location.latitude();
    let longitude = location.longitude();
    let noon = solar_noon(date, longitude, zone);

    let rise = event(noon, latitude, longitude, HORIZON, Side::Morning);
    let set = event(noon, latitude, longitude, HORIZON, Side::Evening);
    let dawn = event(noon, latitude, longitude, CIVIL, Side::Morning);
    let dusk = event(noon, latitude, longitude, CIVIL, Side::Evening);

    let mut out = SunDay {
        date,
        dawn: None,
        sunrise: None,
        sunset: None,
        dusk: None,
        polar: None,
    };
    match (rise, set) {
        (Event::At(rise), Event::At(set)) => {
            out.sunrise = Some(rise);
            out.sunset = Some(set);
            match (dawn, dusk) {
                (Event::At(dawn), Event::At(dusk)) => {
                    out.dawn = Some(dawn);
                    out.dusk = Some(dusk);
                }
                _ => out.polar = Some(Polar::WhiteNight),
            }
        }
        (Event::Never(Stays::Up), _) | (_, Event::Never(Stays::Up)) => {
            out.polar = Some(Polar::MidnightSun);
        }
        _ => {
            out.polar = Some(Polar::Night);
            if let (Event::At(dawn), Event::At(dusk)) = (dawn, dusk) {
                out.dawn = Some(dawn);
                out.dusk = Some(dusk);
            }
        }
    }
    out
}

/// The sun on every day from `from` to `to`, both included; nothing when
/// `to` is before `from`.
#[must_use]
pub fn days(from: Date, to: Date, location: Location, zone: &TimeZone) -> Vec<SunDay> {
    let mut out = Vec::new();
    let mut date = from;
    while date <= to {
        out.push(day(date, location, zone));
        match date.tomorrow() {
            Ok(next) => date = next,
            Err(_) => break,
        }
    }
    out
}

#[derive(Clone, Copy)]
enum Side {
    Morning,
    Evening,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stays {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug)]
enum Event {
    At(Timestamp),
    Never(Stays),
}

/// The solar noon of `date` at `longitude`: the one nearest the date's
/// local noon in `zone`.
fn solar_noon(date: Date, longitude: f64, zone: &TimeZone) -> Timestamp {
    let local_noon = date
        .to_datetime(Time::midnight())
        .checked_add(SignedDuration::from_hours(12))
        .ok()
        .and_then(|noon| zone.to_ambiguous_timestamp(noon).compatible().ok())
        .unwrap_or(Timestamp::UNIX_EPOCH);
    // Mean solar noon at this longitude on the UTC day of the local noon,
    // then moved by whole days to lie within twelve hours of it.
    let utc_day = local_noon.to_zoned(TimeZone::UTC).date();
    let mut guess = at_minutes(utc_day, 720.0 - 4.0 * longitude);
    let half_day = SignedDuration::from_hours(12);
    while guess.duration_since(local_noon) > half_day {
        guess = shift(guess, -1440.0);
    }
    while local_noon.duration_since(guess) > half_day {
        guess = shift(guess, 1440.0);
    }
    // Twice with the equation of time at the estimate.
    for _ in 0..2 {
        let sun = Position::at(guess);
        let day = guess.to_zoned(TimeZone::UTC).date();
        let minutes = 720.0 - 4.0 * longitude - sun.equation_of_time;
        let next = at_minutes(day, minutes);
        // Keep it on the same side of a UTC midnight as the estimate.
        guess = if next.duration_since(guess).abs() > half_day {
            shift(next, if next > guess { -1440.0 } else { 1440.0 })
        } else {
            next
        };
    }
    guess
}

/// When the sun's centre crosses `zenith` on the morning or evening side
/// of `noon`, or that it does not.
fn event(noon: Timestamp, latitude: f64, longitude: f64, zenith: f64, side: Side) -> Event {
    let mut at = noon;
    for _ in 0..2 {
        let sun = Position::at(at);
        let Some(hour_angle) = hour_angle(latitude, sun.declination, zenith) else {
            return Event::Never(stays(latitude, Position::at(noon).declination, zenith));
        };
        // Solar noon at this instant's equation of time.
        let day = at.to_zoned(TimeZone::UTC).date();
        let mut transit = at_minutes(day, 720.0 - 4.0 * longitude - sun.equation_of_time);
        // The transit on the same solar day as `noon`.
        let half_day = SignedDuration::from_hours(12);
        while transit.duration_since(noon) > half_day {
            transit = shift(transit, -1440.0);
        }
        while noon.duration_since(transit) > half_day {
            transit = shift(transit, 1440.0);
        }
        let minutes = 4.0 * hour_angle;
        at = match side {
            Side::Morning => shift(transit, -minutes),
            Side::Evening => shift(transit, minutes),
        };
    }
    Event::At(round_to_second(at))
}

/// Whether the sun stays above or below `zenith` all day.
fn stays(latitude: f64, declination: f64, zenith: f64) -> Stays {
    // The sun's highest altitude at solar noon is 90° − |φ − δ|.
    let highest_zenith = (latitude - declination).abs();
    if highest_zenith > zenith {
        Stays::Down
    } else {
        Stays::Up
    }
}

/// The hour angle in degrees at which the sun's centre stands at
/// `zenith`; none when it does not reach it that day.
fn hour_angle(latitude: f64, declination: f64, zenith: f64) -> Option<f64> {
    let phi = latitude.to_radians();
    let delta = declination.to_radians();
    let cos = zenith.to_radians().cos() / (phi.cos() * delta.cos()) - phi.tan() * delta.tan();
    (-1.0..=1.0).contains(&cos).then(|| cos.acos().to_degrees())
}

/// The sun's declination and the equation of time at an instant.
struct Position {
    /// Degrees.
    declination: f64,
    /// Minutes.
    equation_of_time: f64,
}

impl Position {
    fn at(instant: Timestamp) -> Self {
        // Julian centuries since J2000.0.
        #[expect(
            clippy::cast_precision_loss,
            reason = "seconds since 1970 fit a double's mantissa for millions of years"
        )]
        let seconds = instant.as_second() as f64;
        let julian_day = seconds / 86_400.0 + 2_440_587.5;
        let t = (julian_day - 2_451_545.0) / 36_525.0;

        let mean_longitude = (280.466_46 + t * (36_000.769_83 + t * 0.000_303_2)).rem_euclid(360.0);
        let mean_anomaly = 357.529_11 + t * (35_999.050_29 - 0.000_153_7 * t);
        let eccentricity = 0.016_708_634 - t * (0.000_042_037 + 0.000_000_126_7 * t);
        let m = mean_anomaly.to_radians();
        let centre = m.sin() * (1.914_602 - t * (0.004_817 + 0.000_014 * t))
            + (2.0 * m).sin() * (0.019_993 - 0.000_101 * t)
            + (3.0 * m).sin() * 0.000_289;
        let true_longitude = mean_longitude + centre;
        let omega = (125.04 - 1_934.136 * t).to_radians();
        let apparent_longitude = true_longitude - 0.005_69 - 0.004_78 * omega.sin();
        let mean_obliquity =
            23.0 + (26.0 + (21.448 - t * (46.815 + t * (0.000_59 - t * 0.001_813))) / 60.0) / 60.0;
        let obliquity = (mean_obliquity + 0.002_56 * omega.cos()).to_radians();
        let declination = (obliquity.sin() * apparent_longitude.to_radians().sin())
            .asin()
            .to_degrees();

        let y = (obliquity / 2.0).tan().powi(2);
        let l0 = mean_longitude.to_radians();
        let e = eccentricity;
        let equation = y * (2.0 * l0).sin() - 2.0 * e * m.sin()
            + 4.0 * e * y * m.sin() * (2.0 * l0).cos()
            - 0.5 * y * y * (4.0 * l0).sin()
            - 1.25 * e * e * (2.0 * m).sin();
        Self {
            declination,
            equation_of_time: 4.0 * equation.to_degrees(),
        }
    }
}

/// `minutes` after midnight UTC of `day`.
fn at_minutes(day: Date, minutes: f64) -> Timestamp {
    let midnight = day
        .to_zoned(TimeZone::UTC)
        .map(|z| z.timestamp())
        .unwrap_or(Timestamp::UNIX_EPOCH);
    shift(midnight, minutes)
}

fn shift(instant: Timestamp, minutes: f64) -> Timestamp {
    instant
        .checked_add(SignedDuration::from_secs_f64(minutes * 60.0))
        .unwrap_or(instant)
}

fn round_to_second(instant: Timestamp) -> Timestamp {
    let nanos = instant.subsec_nanosecond();
    let whole = Timestamp::from_second(instant.as_second()).unwrap_or(instant);
    if nanos >= 500_000_000 {
        whole
            .checked_add(SignedDuration::from_secs(1))
            .unwrap_or(whole)
    } else {
        whole
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests may unwrap")]

    use super::*;

    fn place(latitude: f64, longitude: f64) -> Location {
        Location::new(latitude, longitude).unwrap()
    }

    fn zone(name: &str) -> TimeZone {
        TimeZone::get(name).unwrap()
    }

    /// The local clock time of an instant, `HH:MM`, and the date it falls on.
    fn local(instant: Option<Timestamp>, zone: &TimeZone) -> (Date, i32) {
        let zoned = instant.expect("an instant").to_zoned(zone.clone());
        let time = zoned.time();
        (
            zoned.date(),
            i32::from(time.hour()) * 60 + i32::from(time.minute()),
        )
    }

    /// Within two minutes of a published `HH:MM` on `date`: the tables
    /// round to the minute and name a city's centre, not two decimals.
    fn near(instant: Option<Timestamp>, zone: &TimeZone, date: Date, hhmm: &str) {
        let (h, m) = hhmm.split_once(':').unwrap();
        let want = h.parse::<i32>().unwrap() * 60 + m.parse::<i32>().unwrap();
        let (got_date, got) = local(instant, zone);
        assert_eq!(got_date, date, "{hhmm} on the wrong day: {instant:?}");
        assert!(
            (got - want).abs() <= 2,
            "{hhmm} wanted, got {:02}:{:02}",
            got / 60,
            got % 60
        );
    }

    fn check(sun: &SunDay, zone: &TimeZone, times: [&str; 4]) {
        let d = sun.date;
        assert_eq!(sun.polar, None, "{sun:?}");
        near(sun.dawn, zone, d, times[0]);
        near(sun.sunrise, zone, d, times[1]);
        near(sun.sunset, zone, d, times[2]);
        near(sun.dusk, zone, d, times[3]);
    }

    // The published values below are from timeanddate.com's monthly sun
    // tables for 2026 (with refraction), read on 2026-12-07.

    #[test]
    fn berlin_through_the_year() {
        let berlin = place(52.52, 13.40);
        let z = zone("Europe/Berlin");
        for (date, times) in [
            (
                jiff::civil::date(2026, 6, 21),
                ["03:53", "04:43", "21:33", "22:23"],
            ),
            (
                jiff::civil::date(2026, 12, 21),
                ["07:33", "08:14", "15:54", "16:35"],
            ),
        ] {
            check(&day(date, berlin, &z), &z, times);
        }
    }

    /// The local times jump by an hour across the change to summer time;
    /// the instants do not.
    #[test]
    fn berlin_across_daylight_saving_time() {
        let berlin = place(52.52, 13.40);
        let z = zone("Europe/Berlin");
        let before = day(jiff::civil::date(2026, 3, 28), berlin, &z);
        let after = day(jiff::civil::date(2026, 3, 29), berlin, &z);
        check(&before, &z, ["05:16", "05:50", "18:33", "19:08"]);
        check(&after, &z, ["06:13", "06:48", "19:35", "20:09"]);
        let step = after
            .sunrise
            .unwrap()
            .duration_since(before.sunrise.unwrap());
        // A day minus the two minutes the sunrise moves in late March.
        assert!(step < SignedDuration::from_hours(24), "{step:?}");
        assert!(step > SignedDuration::from_mins(23 * 60 + 55), "{step:?}");
    }

    #[test]
    fn sydney_in_the_south() {
        let sydney = place(-33.87, 151.21);
        let z = zone("Australia/Sydney");
        check(
            &day(jiff::civil::date(2026, 6, 21), sydney, &z),
            &z,
            ["06:32", "06:59", "16:53", "17:21"],
        );
        check(
            &day(jiff::civil::date(2026, 12, 21), sydney, &z),
            &z,
            ["05:11", "05:40", "20:05", "20:34"],
        );
    }

    /// In Helsinki at midsummer civil dusk falls after midnight, on the
    /// next date.
    #[test]
    fn helsinki_dusk_after_midnight() {
        let helsinki = place(60.17, 24.94);
        let z = zone("Europe/Helsinki");
        let date = jiff::civil::date(2026, 6, 21);
        let sun = day(date, helsinki, &z);
        assert_eq!(sun.polar, None, "{sun:?}");
        near(sun.dawn, &z, date, "02:01");
        near(sun.sunrise, &z, date, "03:54");
        near(sun.sunset, &z, date, "22:49");
        near(sun.dusk, &z, date.tomorrow().unwrap(), "00:42");
    }

    #[test]
    fn tromso_polar_night_with_twilight() {
        let tromso = place(69.65, 18.96);
        let z = zone("Europe/Oslo");
        let date = jiff::civil::date(2026, 12, 21);
        let sun = day(date, tromso, &z);
        assert_eq!(sun.polar, Some(Polar::Night));
        assert_eq!((sun.sunrise, sun.sunset), (None, None));
        near(sun.dawn, &z, date, "09:31");
        near(sun.dusk, &z, date, "13:53");
    }

    #[test]
    fn tromso_midnight_sun() {
        let tromso = place(69.65, 18.96);
        let z = zone("Europe/Oslo");
        let sun = day(jiff::civil::date(2026, 6, 21), tromso, &z);
        assert_eq!(sun.polar, Some(Polar::MidnightSun));
        assert_eq!(
            (sun.dawn, sun.sunrise, sun.sunset, sun.dusk),
            (None, None, None, None)
        );
    }

    /// Above about 61° the sun sets at midsummer but stays within 6° of
    /// the horizon: a white night, as in Trondheim (its lowest is about
    /// −3°; St Petersburg, at −6.6°, just misses it).
    #[test]
    fn white_night() {
        let trondheim = place(63.43, 10.40);
        let z = zone("Europe/Oslo");
        let sun = day(jiff::civil::date(2026, 6, 21), trondheim, &z);
        assert_eq!(sun.polar, Some(Polar::WhiteNight), "{sun:?}");
        assert!(sun.sunrise.is_some() && sun.sunset.is_some());
        assert_eq!((sun.dawn, sun.dusk), (None, None));
    }

    /// Near the pole in winter the sun does not even come within 6°.
    #[test]
    fn polar_night_without_twilight() {
        let svalbard = place(78.22, 15.65);
        let z = zone("Arctic/Longyearbyen");
        let sun = day(jiff::civil::date(2026, 12, 21), svalbard, &z);
        assert_eq!(sun.polar, Some(Polar::Night));
        assert_eq!(
            (sun.dawn, sun.sunrise, sun.sunset, sun.dusk),
            (None, None, None, None)
        );
    }

    /// A zone far from its longitude: Kiritimati keeps UTC+14 at 157° W.
    /// The day's events still lie on that local date.
    #[test]
    fn a_zone_far_from_its_longitude() {
        let kiritimati = place(1.87, -157.36);
        let z = zone("Pacific/Kiritimati");
        let date = jiff::civil::date(2026, 12, 21);
        let sun = day(date, kiritimati, &z);
        assert_eq!(local(sun.sunrise, &z).0, date, "{sun:?}");
        assert_eq!(local(sun.sunset, &z).0, date, "{sun:?}");
    }

    #[test]
    fn days_counts_both_ends() {
        let berlin = place(52.52, 13.40);
        let z = zone("Europe/Berlin");
        let from = jiff::civil::date(2026, 12, 7);
        let to = jiff::civil::date(2026, 12, 13);
        let week = days(from, to, berlin, &z);
        assert_eq!(week.len(), 7);
        assert_eq!(week[0].date, from);
        assert_eq!(week[6].date, to);
        assert!(days(to, from, berlin, &z).is_empty());
    }
}
