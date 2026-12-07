// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// Daylight in the calendar (ADR 0158 §3): night, twilight and day in the
// hour scale of the day and week views, and a fine line at sunrise and
// sunset in each day's column. samu-core computes the sun (`GET /sun`);
// nothing here does astronomy, it only lays the instants onto the days the
// browser draws.
//
// The account's days and the browser's may differ, and dusk may fall
// after midnight in a summer far north. So the days' instants become one
// timeline of changes, and a drawn day takes what of it falls between its
// own midnights.

import { api } from "./api.js";
import { state, update } from "./state.js";

const MINUTES = 24 * 60;

// What each instant of a day begins.
const BEGINS = [
  ["dawn", "twilight"],
  ["sunrise", "day"],
  ["sunset", "twilight"],
  ["dusk", "night"],
];
// What came before the first change of the timeline.
const BEFORE = { twilight: "night", day: "twilight", night: "twilight" };

const midnight = (day) => new Date(`${day}T00:00:00`);

// The changes of the sun, in order: { at: Date, phase }. A day without any
// (a polar night without twilight, midnight sun) holds its phase from its
// midnight on.
export function timeline(sunDays) {
  const changes = [];
  for (const sun of sunDays) {
    const own = BEGINS.filter(([key]) => sun[key]).map(([key, phase]) => ({ at: new Date(sun[key]), phase, key }));
    if (own.length) changes.push(...own);
    else if (sun.polar === "midnight_sun") changes.push({ at: midnight(sun.date), phase: "day" });
    else if (sun.polar === "night") changes.push({ at: midnight(sun.date), phase: "night" });
  }
  return changes.sort((a, b) => a.at - b.at);
}

// The phases of one drawn day, as [{ from, to, phase }] in minutes after
// its midnight, covering the whole day; none without any sun.
export function phases(changes, day) {
  if (!changes.length) return [];
  const start = midnight(day);
  const minute = (date) => Math.max(0, Math.min(MINUTES, Math.round((date - start) / 60000)));
  const before = changes.filter((c) => c.at <= start);
  let phase = before.length ? before[before.length - 1].phase : BEFORE[changes[0].phase];
  let from = 0;
  const out = [];
  for (const c of changes) {
    const at = minute(c.at);
    if (at <= 0) continue;
    if (at >= MINUTES) break;
    if (c.phase === phase) continue;
    if (at > from) out.push({ from, to: at, phase });
    from = at;
    phase = c.phase;
  }
  out.push({ from, to: MINUTES, phase });
  return out;
}

// The hour scale's background: hard stops between the phases.
export function gradient(parts) {
  if (!parts.length) return null;
  const pct = (m) => `${((m / MINUTES) * 100).toFixed(3)}%`;
  const stops = parts.map((p) => `var(--sun-${p.phase}) ${pct(p.from)} ${pct(p.to)}`);
  return `linear-gradient(to bottom, ${stops.join(", ")})`;
}

// Sunrise and sunset on one drawn day: [{ minute, key }].
export function lines(changes, day) {
  const start = midnight(day);
  return changes
    .filter((c) => c.key === "sunrise" || c.key === "sunset")
    .map((c) => ({ minute: Math.round((c.at - start) / 60000), key: c.key }))
    .filter((l) => l.minute >= 0 && l.minute < MINUTES);
}

// The location as typed in the settings, "latitude, longitude" in
// degrees: { latitude, longitude } to two decimals, null for none (empty),
// undefined when it is not one.
export function parseLocation(text) {
  const trimmed = text.trim();
  if (!trimmed) return null;
  const parts = trimmed.split(",").map((p) => p.trim());
  if (parts.length !== 2 || parts.some((p) => !/^[-+]?\d+(\.\d+)?$/.test(p))) return undefined;
  const [latitude, longitude] = parts.map(Number);
  if (Math.abs(latitude) > 90 || Math.abs(longitude) > 180) return undefined;
  const two = (n) => Math.round(n * 100) / 100;
  return { latitude: two(latitude), longitude: two(longitude) };
}

export const locationText = (location) => (location ? `${location.latitude.toFixed(2)}, ${location.longitude.toFixed(2)}` : "");

// --- Asked of the server -----------------------------------------------------

// Asked once per days and location; nothing without a location. The
// caller asks a day more on each side, as the account's days may differ
// from the browser's.
let fetched = { key: null, data: null };
export function sunDays(from, to) {
  const location = state.accountSettings?.location;
  if (!location) return [];
  const key = `${from}|${to}|${location.latitude},${location.longitude}`;
  if (fetched.key === key) return fetched.data ?? [];
  fetched = { key, data: null };
  const asked = fetched;
  api
    .sun(from, to)
    .then((data) => {
      asked.data = data;
      if (fetched === asked) update({});
    })
    // Without the sun the calendar is drawn as before.
    .catch(() => {
      asked.data = [];
    });
  return [];
}
