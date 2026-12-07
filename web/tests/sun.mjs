// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// Daylight in the calendar (web/lib/sun.js, ADR 0158 §3): the sun's
// instants laid onto the days the browser draws. Run by `make check` with
// node, no packages. Synthetic data.

process.env.TZ = "Europe/Berlin";

const root = new URL("../../", import.meta.url);
const { gradient, lines, locationText, parseLocation, phases, timeline } = await import(new URL("web/lib/sun.js", root));

let failed = 0;
let checked = 0;
const check = (what, got, want) => {
  checked += 1;
  const g = JSON.stringify(got);
  const w = JSON.stringify(want);
  if (g !== w) {
    failed += 1;
    console.error(`${what}\n  got  ${g}\n  want ${w}`);
  }
};

const hm = (m) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
const shown = (parts) => parts.map((p) => `${p.phase} ${hm(p.from)}-${hm(p.to)}`);

// A winter day in Berlin (UTC+1).
const winter = [
  { date: "2026-12-20", dawn: "2026-12-20T06:33:00Z", sunrise: "2026-12-20T07:13:00Z", sunset: "2026-12-20T14:53:00Z", dusk: "2026-12-20T15:34:00Z" },
  { date: "2026-12-21", dawn: "2026-12-21T06:33:00Z", sunrise: "2026-12-21T07:14:00Z", sunset: "2026-12-21T14:54:00Z", dusk: "2026-12-21T15:35:00Z" },
  { date: "2026-12-22", dawn: "2026-12-22T06:34:00Z", sunrise: "2026-12-22T07:14:00Z", sunset: "2026-12-22T14:54:00Z", dusk: "2026-12-22T15:35:00Z" },
];
const w = timeline(winter);
check("a winter day: night, twilight, day, twilight, night", shown(phases(w, "2026-12-21")), [
  "night 00:00-07:33",
  "twilight 07:33-08:14",
  "day 08:14-15:54",
  "twilight 15:54-16:35",
  "night 16:35-24:00",
]);
check("sunrise and sunset as lines", lines(w, "2026-12-21"), [
  { minute: 8 * 60 + 14, key: "sunrise" },
  { minute: 15 * 60 + 54, key: "sunset" },
]);
check(
  "the scale's background has hard stops",
  gradient(phases(w, "2026-12-21")).startsWith("linear-gradient(to bottom, var(--sun-night) 0.000% 31.458%, var(--sun-twilight) 31.458%"),
  true,
);
check("the first day asked knows the night before its dawn", phases(w, "2026-12-20")[0].phase, "night");
check("without the sun nothing", [phases([], "2026-12-21"), gradient([])], [[], null]);

// Dusk after midnight, as far north at midsummer: the day drawn starts
// in the twilight of the evening before, and ends in its own.
const north = [
  { date: "2026-06-20", dawn: "2026-06-19T23:40:00Z", sunrise: "2026-06-20T00:54:00Z", sunset: "2026-06-20T19:49:00Z", dusk: "2026-06-20T22:30:00Z" },
  { date: "2026-06-21", dawn: "2026-06-20T23:40:00Z", sunrise: "2026-06-21T00:54:00Z", sunset: "2026-06-21T19:49:00Z", dusk: "2026-06-21T22:30:00Z" },
];
check("dusk after midnight", shown(phases(timeline(north), "2026-06-21")), [
  "twilight 00:00-00:30",
  "night 00:30-01:40",
  "twilight 01:40-02:54",
  "day 02:54-21:49",
  "twilight 21:49-24:00",
]);

// A white night: rises and sets, no dawn or dusk.
const white = [
  { date: "2026-06-21", sunrise: "2026-06-21T01:30:00Z", sunset: "2026-06-21T21:30:00Z", polar: "white_night" },
  { date: "2026-06-22", sunrise: "2026-06-22T01:30:00Z", sunset: "2026-06-22T21:30:00Z", polar: "white_night" },
];
check("a white night is twilight, never night", shown(phases(timeline(white), "2026-06-22")), [
  "twilight 00:00-03:30",
  "day 03:30-23:30",
  "twilight 23:30-24:00",
]);

// Polar night with twilight around noon, then without, then midnight sun.
const polar = [
  { date: "2026-12-21", dawn: "2026-12-21T08:31:00Z", dusk: "2026-12-21T12:53:00Z", polar: "night" },
];
check("polar night with twilight", shown(phases(timeline(polar), "2026-12-21")), [
  "night 00:00-09:31",
  "twilight 09:31-13:53",
  "night 13:53-24:00",
]);
check("and no lines", lines(timeline(polar), "2026-12-21"), []);
check("polar night without twilight", shown(phases(timeline([{ date: "2026-12-21", polar: "night" }]), "2026-12-21")), ["night 00:00-24:00"]);
check("midnight sun", shown(phases(timeline([{ date: "2026-06-21", polar: "midnight_sun" }]), "2026-06-21")), ["day 00:00-24:00"]);

// The field in the settings.
check("a location as typed", parseLocation(" 52.5167, 13.405 "), { latitude: 52.52, longitude: 13.41 });
check("south and west", parseLocation("-33.87,-70.65"), { latitude: -33.87, longitude: -70.65 });
check("empty is none", parseLocation("  "), null);
for (const bad of ["52.52", "95, 13", "52.52, 190", "nord, ost", "52,5, 13,4"]) check(`not a location: ${bad}`, parseLocation(bad), undefined);
check("shown with two decimals", locationText({ latitude: 52.5, longitude: 13.4 }), "52.50, 13.40");
check("none shows empty", locationText(undefined), "");

if (failed) {
  console.error(`sun: ${failed} of ${checked} checks failed`);
  process.exit(1);
}
console.log(`sun: ${checked} checks passed`);
