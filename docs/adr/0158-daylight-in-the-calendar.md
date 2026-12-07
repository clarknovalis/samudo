---
number: 0158
title: Daylight in the calendar – night, twilight and day in the hour scale of the day and week views, from a location in the account's settings
status: accepted
date: 2026-12-07
adds_to: ["0045", "0047"]
---

# 0158 – Daylight in the calendar

## Context

The day and week views of the calendar (0047 §11) draw 24 equal hours.
Whether an hour is dark or light is not on the screen, yet it matters
when a day is planned: a walk, a ride, work at the window, in December
more than in June.

Other calendars show it in different ways. Some shade the night in the
grid; some print sunrise and sunset in the day's head; weather apps draw
a band from night through twilight to day.

To compute it samudo needs a place on earth. Three sources come to mind:

- the browser's or phone's location: asks for a permission, differs per
  device, and a laptop on a trip moves the sun of the whole account;
- an estimate from the account's zone: `Europe/Berlin` covers Aachen and
  Görlitz, nearly an hour of sunrise apart;
- a field in the account's settings (0045 §4): set once, the same on
  every device, no permission.

The sun's position follows from date, latitude and longitude by the
NOAA's solar calculator, a few dozen lines of arithmetic, without a
network or a dependency.

## Decision

1. **The location is a setting of the account**: `location` on the
   settings object (0045 §4), latitude and longitude in degrees, written
   as a whole (LWW over both, so they cannot be torn apart), none by
   default. It is kept to two decimals, about a kilometre, which is far
   more than the sun needs and less than an address. Not the device's
   location and not an estimate from the zone.
2. **Computed in `samu-core`**: a module `sun` gives for a local date, a
   location and the zone the instants of civil dawn, sunrise, sunset and
   civil dusk (the sun 6° below the horizon, and the upper limb at the
   horizon with refraction, as the NOAA calculator does). A day when the
   sun does not rise or does not set, or twilight lasts all night, has
   the matching instants absent and says which (polar night, midnight
   sun, white night). Tests against published tables at a few places,
   across a change of daylight saving time.
3. **In the web**, day and week views only:
   - the **hour scale** on the left gets a background in three tones:
     night, twilight, day. In the week view it follows the first day
     shown; the minutes of difference within a week do not show at the
     scale's size.
   - In the **grid**, each day gets a fine line at sunrise and one at
     sunset, in the twilight's colour, behind appointments, tasks and
     timebox bands (0157 §3). The hour lines stay as they are.
   - Without a location nothing is drawn. The month and list views show
     nothing.
4. **Interface**:
   - `samu-api`, a new version with fixtures: `AccountSettings.location`
     (`{ "latitude": 52.52, "longitude": 13.40 }`, absent when none); `GET
     /sun?from&to` with one `SunDay { date, dawn, sunrise, sunset, dusk,
     polar }` per day, for clients without `samu-core`, like
     `/timeboxes/occurrences` (0157 §7). A restricted session (0095)
     may not ask it, as the location is the account's.
   - `samu-store`: a numbered migration adds the column to `settings`.
   - CLI: `samu settings set location 52.52,13.40` (and `none`), `samu
     sun [--from --to]`.
   - The web's settings get the field under "Calendar", as "latitude,
     longitude", with a word on what it is for.
5. **Not in this round**: the app (its calendar can ask `samu-core`
   directly, a task of its own), the sun in the forecast's list, other
   twilights (nautical, astronomical), the moon.

## Consequences

- Work lands on a feature branch (ADR 0138): a migration and a new
  version of `samu-api`.
- The location is personal data in the account's file and in every
  device's mirror, like the rest of the settings. Two decimals keep it
  coarse.
- catastr needs no change.
- User documentation: the calendar section of the web page and the
  settings.

## Changes

- 2026-12-07: drafted.
- 2026-12-07: accepted as drafted.
- 2026-12-07: built; §4 adds that a restricted session may not ask
  `/sun`.
- 2026-12-07: the app follows §3 in its day and week views and takes the
  location in its calendar settings; samu-mobile lays the sun onto the
  days, so the app draws without counting.
