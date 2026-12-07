// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `samu sun`: dawn, sunrise, sunset and dusk at the account's location
//! (ADR 0158 §4).

use anyhow::Result;
use samu_api::{Polar, SunDay};
use serde_json::{Value, json};

use crate::config::Config;
use crate::output::{Format, emit};
use crate::signed_in;

pub(crate) fn run(
    config: &Config,
    format: Format,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<()> {
    let client = signed_in(config)?;
    let mut query = Vec::new();
    for (name, value) in [("from", from), ("to", to)] {
        if let Some(value) = value {
            let day: jiff::civil::Date = value
                .parse()
                .map_err(|e| anyhow::anyhow!("--{name} {value:?} is not a day: {e}"))?;
            query.push(format!("{name}={day}"));
        }
    }
    let path = format!("/sun?{}", query.join("&"));
    let days: Vec<SunDay> = serde_json::from_value(client.call("GET", &path, None)?.json()?)?;
    if days.is_empty() {
        eprintln!("no location set; samu settings set location <latitude>,<longitude>");
    }
    let records: Vec<Value> = days.iter().map(record).collect();
    emit(
        format,
        &records,
        &["date", "dawn", "sunrise", "sunset", "dusk", "polar"],
    )
}

fn record(day: &SunDay) -> Value {
    let polar = day.polar.map(|p| match p {
        Polar::Night => "night",
        Polar::MidnightSun => "midnight_sun",
        Polar::WhiteNight => "white_night",
        Polar::Unknown => "unknown",
    });
    json!({
        "date": day.date,
        "dawn": day.dawn,
        "sunrise": day.sunrise,
        "sunset": day.sunset,
        "dusk": day.dusk,
        "polar": polar,
    })
}
