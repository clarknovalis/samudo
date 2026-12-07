// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// What dragging in the calendar writes (web/lib/calendardrop.js, ADR 0152
// §3, §4): where a drop snaps to, what it writes for one task and for
// several, and which field a stretched block changes. Run by `make check`
// with node, no packages. Synthetic data.

// The grid is drawn in the browser's zone; the test has one of its own.
process.env.TZ = "Europe/Berlin";

const root = new URL("../../", import.meta.url);
const { STEP, appointmentAt, appointmentOnDay, appointmentStretched, appointmentToDay, dropAt, dropBack, dropOnDay, lengthOf, minuteAt, moveToDay, period, resized, snap, sourceKey, sourceOf, sources, seriesTimes, spanOf, stripShows, timeboxBlocks } = await import(
  new URL("web/lib/calendardrop.js", root)
);
const { atInstant } = await import(new URL("web/lib/zoned.js", root));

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

// --- Where a drop lands ----------------------------------------------------

check("the step is a quarter of an hour", STEP, 15);
check("a pixel is a minute at 60 px an hour", minuteAt(90, 60), 90);
check("and less at 44", Math.round(minuteAt(44 * 9.5, 44)), 570);
check("on a step it stays", snap(600), 600);
check("inside a step it goes to its start", snap(614), 600);
check("the next step starts at its minute", snap(615), 615);
check("above the day is midnight", snap(-20), 0);
check("the last step of the day is the last place", snap(23 * 60 + 53), 23 * 60 + 45);
check("below the day as well", snap(24 * 60 + 30), 23 * 60 + 45);

// --- How long a block is ---------------------------------------------------

check("without anything half an hour", lengthOf({}), 30);
check("the estimate", lengthOf({ estimate: "PT1H30M" }), 90);
check("the planned duration before the estimate", lengthOf({ estimate: "PT1H30M", planned_duration: "PT45M" }), 45);
check("minutes as a period", [period(15), period(60), period(90), period(135)], ["PT15M", "PT1H", "PT1H30M", "PT2H15M"]);

// --- A drop into the grid --------------------------------------------------

const a = { id: "a", title: "first", estimate: "PT1H", due: { date: "2026-12-04" }, defer: { date: "2026-12-01" } };
const b = { id: "b", title: "second" };
const c = { id: "c", title: "third", planned_duration: "PT45M", estimate: "PT3H" };

check("one task at its place, in the account's zone", dropAt([a], "2026-12-02", 14 * 60 + 15, "Europe/Berlin"), [
  { id: "a", field: "planned", value: { at: "2026-12-02T14:15:00+01:00[Europe/Berlin]" } },
]);
check(
  "several one after the other, each with its length",
  dropAt([a, b, c], "2026-12-02", 9 * 60, "Europe/Berlin").map((x) => [x.id, x.value.at]),
  [
    ["a", "2026-12-02T09:00:00+01:00[Europe/Berlin]"],
    ["b", "2026-12-02T10:00:00+01:00[Europe/Berlin]"],
    ["c", "2026-12-02T10:30:00+01:00[Europe/Berlin]"],
  ],
);
// Short tasks would put the next one off the grid: 13:01, 13:06.
const quick = [
  { id: "q1", estimate: "PT1M" },
  { id: "q2", estimate: "PT5M" },
  { id: "q3", estimate: "PT20M" },
  { id: "q4" },
];
check(
  "each of several starts on the grid",
  dropAt(quick, "2026-12-03", 13 * 60, "Europe/Berlin").map((x) => x.value.at.slice(11, 16)),
  ["13:00", "13:15", "13:30", "14:00"],
);
check("what a drop covers, from the first start to the last end", [spanOf(quick), spanOf([a, b, c]), spanOf([b]), spanOf([])], [90, 135, 30, 0]);
check(
  "a drop writes planned and nothing else",
  [...new Set(dropAt([a, b, c], "2026-12-02", 9 * 60, "Europe/Berlin").map((x) => x.field))],
  ["planned"],
);
check("in summer the offset is the zone's", dropAt([b], "2026-07-01", 8 * 60, "Europe/Berlin")[0].value.at, "2026-07-01T08:00:00+02:00[Europe/Berlin]");
// The place in the grid is this browser's 14:00; an account in another
// zone gets the same instant in its own words.
check("an account elsewhere gets the same instant", dropAt([b], "2026-12-02", 14 * 60, "America/New_York")[0].value.at, "2026-12-02T08:00:00-05:00[America/New_York]");
check(
  "and the instant is the one of the grid",
  new Date(dropAt([b], "2026-12-02", 14 * 60, "America/New_York")[0].value.at.replace(/\[.*\]$/, "")).getTime(),
  new Date("2026-12-02T14:00:00").getTime(),
);
check("a zone nobody knows leaves the browser's", dropAt([b], "2026-12-02", 14 * 60, "Nowhere/Never")[0].value.at, "2026-12-02T14:00:00+01:00[Europe/Berlin]");
check("no zone as well", dropAt([b], "2026-12-02", 14 * 60, null)[0].value.at, "2026-12-02T14:00:00+01:00[Europe/Berlin]");
// The night the clocks go back: two tasks of an hour from 01:00 on.
check(
  "across the end of summer time the second follows the first",
  dropAt([a, { id: "d", estimate: "PT1H" }], "2026-10-25", 60, "Europe/Berlin").map((x) => x.value.at),
  ["2026-10-25T01:00:00+02:00[Europe/Berlin]", "2026-10-25T02:00:00+02:00[Europe/Berlin]"],
);
check("an instant in a zone, to the minute", atInstant(Date.UTC(2026, 11, 2, 13, 0, 59), "Europe/Berlin"), "2026-12-02T14:00:00+01:00[Europe/Berlin]");
check("nothing dropped writes nothing", dropAt([], "2026-12-02", 600, "Europe/Berlin"), []);
check("no day writes nothing", dropAt([a], "never", 600, "Europe/Berlin"), []);

// --- A whole day, and back --------------------------------------------------

const timed = { id: "t", planned: { at: "2026-12-02T14:15:00+01:00[Europe/Berlin]" } };
const dayed = { id: "w", planned: { date: "2026-12-03" } };
check("the band makes it a whole day", dropOnDay([a, timed], "2026-12-03"), [
  { id: "a", field: "planned", value: { date: "2026-12-03" } },
  { id: "t", field: "planned", value: { date: "2026-12-03" } },
]);
check("on its own day nothing is written", dropOnDay([dayed], "2026-12-03"), []);
check("back onto the strip clears it", dropBack([timed, dayed, b]), [
  { id: "t", field: "planned", value: null },
  { id: "w", field: "planned", value: null },
]);

// --- A line of the month, moved to another day ------------------------------

check("a time of day is kept on the new day", moveToDay([timed], "2026-12-05"), [
  { id: "t", field: "planned", value: { at: "2026-12-05T14:15:00+01:00[Europe/Berlin]" } },
]);
check(
  "with the offset the zone has there",
  moveToDay([{ id: "s", planned: { at: "2026-10-23T09:00:00+02:00[Europe/Berlin]" } }], "2026-10-26"),
  [{ id: "s", field: "planned", value: { at: "2026-10-26T09:00:00+01:00[Europe/Berlin]" } }],
);
check("a whole day stays one, a task without a day gets one", moveToDay([dayed, b], "2026-12-05"), [
  { id: "w", field: "planned", value: { date: "2026-12-05" } },
  { id: "b", field: "planned", value: { date: "2026-12-05" } },
]);
check("on the day it is drawn on nothing is written", moveToDay([timed, dayed], "2026-12-02").concat(moveToDay([dayed], "2026-12-03")), [
  { id: "w", field: "planned", value: { date: "2026-12-02" } },
]);
// 20:00 in New York is drawn on the next day in Berlin, at 02:00: one day
// on in the month is one day on there.
const far = { id: "f", planned: { at: "2026-12-02T20:00:00-05:00[America/New_York]" } };
check("a time in another zone moves by the days between", moveToDay([far], "2026-12-04"), [
  { id: "f", field: "planned", value: { at: "2026-12-03T20:00:00-05:00[America/New_York]" } },
]);
check("and stays on the day it is drawn on", moveToDay([far], "2026-12-03"), []);
check("only `planned` is written", moveToDay([{ ...a, planned: { date: "2026-12-01" } }], "2026-12-05"), [
  { id: "a", field: "planned", value: { date: "2026-12-05" } },
]);

// --- Stretching a block ------------------------------------------------------

check("the edge writes the estimate", resized(a, 100), { id: "a", field: "estimate", value: "PT1H45M" });
check("a task without one gets one", resized(b, 60), { id: "b", field: "estimate", value: "PT1H" });
check("with a planned duration it is that field", resized(c, 95), { id: "c", field: "planned_duration", value: "PT1H30M" });
check("never shorter than a step", resized(a, 3), { id: "a", field: "estimate", value: "PT15M" });
check("the same length writes nothing", resized(a, 62), null);
check("nor for the planned duration", resized(c, 44), null);

// --- What the strip shows -----------------------------------------------------

const status = (task, available = true) => ({ task, available });
check("an open, available task", stripShows(status(b)), true);
check("one planned for a whole day stays", stripShows(status(dayed)), true);
check("one planned at a time is in the grid", stripShows(status(timed)), false);
check("one that is not available", stripShows(status(b, false)), false);
check("a completed one", stripShows(status({ id: "x", completed_at: "2026-12-01T10:00:00Z" })), false);
check("a dropped one", stripShows(status({ id: "y", dropped_at: "2026-12-01T10:00:00Z" })), false);

// --- Its sources ----------------------------------------------------------------

const perspectives = [
  { id: "p2", title: "Second", position: 2 },
  { id: "pb", title: "Blocks", position: 0, blocks: [{ view: "inbox" }] },
  { id: "p1", title: "First", position: 1 },
];
check("today, the inbox, the plain perspectives in their order", sources(perspectives).map(sourceKey), ["today", "inbox", "p1", "p2"]);
check("a perspective is a view", sources(perspectives)[2], { kind: "perspective", perspective: "p1" });
check("what was kept", sourceOf("p2", perspectives), { kind: "perspective", perspective: "p2" });
check("the inbox kept", sourceOf("inbox", perspectives), { kind: "inbox" });
check("nothing kept is today", sourceOf(undefined, perspectives), { kind: "today" });
check("a perspective that is gone is today", sourceOf("p9", perspectives), { kind: "today" });
check("a block perspective is no source", sourceOf("pb", perspectives), { kind: "today" });

// Timeboxes after the perspectives, in their order (ADR 0157 §3); a box's
// key cannot be taken for a perspective's.
const boxes = [
  { id: "b2", title: "Lesen", position: 1 },
  { id: "b1", title: "Vibecoding", position: 0 },
];
check("the boxes after the perspectives", sources(perspectives, boxes).map(sourceKey), ["today", "inbox", "p1", "p2", "timebox:b1", "timebox:b2"]);
{
  // ADR 0157 §9: templates first, then the blocks not over yet by start;
  // a skip and a block that is over are none.
  const soon = (h) => new Date(Date.now() + h * 3600000).toISOString();
  const placed = [
    ...boxes,
    { id: "k2", title: "Brief", position: 0, start: soon(5), end: soon(6) },
    { id: "k1", title: "Brief", position: 0, start: soon(1), end: soon(2) },
    { id: "k0", title: "Alt", position: 0, start: soon(-3), end: soon(-2) },
    { id: "k3", title: "x", position: 0, template: "b1", replaces: soon(3) },
  ];
  check("blocks after the templates", sources([], placed).map(sourceKey), ["today", "inbox", "timebox:b1", "timebox:b2", "timebox:k1", "timebox:k2"]);
}
check("a box kept", sourceOf("timebox:b2", perspectives, boxes), { kind: "timebox", timebox: "b2" });
check("a box that is gone is today", sourceOf("timebox:b9", perspectives, boxes), { kind: "today" });
check("a box's id is no perspective's key", sourceOf("b1", perspectives, boxes), { kind: "today" });
{
  const bands = timeboxBlocks(
    [
      { timebox: "b1", start: "2026-12-07T16:00:00Z", end: "2026-12-07T18:00:00Z" },
      { timebox: "gone", start: "2026-12-07T16:00:00Z", end: "2026-12-07T18:00:00Z" },
    ],
    boxes,
  );
  check("one band per occurrence of a box there is", bands.map((b) => [b.kind, b.timebox.id]), [["timebox", "b1"]]);
  // 16:00 UTC is 17:00 in Berlin, where the grid is drawn.
  check("its start as a Date", [bands[0].start.getHours(), bands[0].end.getHours()], [17, 19]);
}

// --- Appointments moved and stretched (ADR 0068 §11, ADR 0152 §4) ----------

const B = "Europe/Berlin";
const meeting = { start: { at: `2026-12-02T10:00:00+01:00[${B}]` }, end: { at: `2026-12-02T11:30:00+01:00[${B}]` } };
check("into the grid it keeps its length and zone", appointmentAt(meeting, "2026-12-03", 14 * 60 + 15, B), {
  start: { at: `2026-12-03T14:15:00+01:00[${B}]` },
  end: { at: `2026-12-03T15:45:00+01:00[${B}]` },
});
check("on its own place nothing changes", appointmentAt(meeting, "2026-12-02", 600, B), null);
check("in its own zone, not the account's", appointmentAt({ start: { at: "2026-12-02T10:00:00-05:00[America/New_York]" } }, "2026-12-02", 600, B), {
  start: { at: "2026-12-02T04:00:00-05:00[America/New_York]" },
});
check("across the change of the offset the length stays", appointmentAt(meeting, "2026-03-29", 60, B), {
  start: { at: `2026-03-29T01:00:00+01:00[${B}]` },
  end: { at: `2026-03-29T03:30:00+02:00[${B}]` },
});
const holiday = { start: { date: "2026-12-24" }, end: { date: "2026-12-27" } };
check("a whole day into the grid is an hour", appointmentAt(holiday, "2026-12-24", 9 * 60, B), {
  start: { at: `2026-12-24T09:00:00+01:00[${B}]` },
  end: { at: `2026-12-24T10:00:00+01:00[${B}]` },
});
check("whole days onto the band keep how many", appointmentOnDay(holiday, "2026-12-28"), { start: { date: "2026-12-28" }, end: { date: "2026-12-31" } });
check("on their own day nothing changes", appointmentOnDay(holiday, "2026-12-24"), null);
check("a time onto the band is that day", appointmentOnDay(meeting, "2026-12-05"), { start: { date: "2026-12-05" }, end: { date: "2026-12-06" } });
check(
  "one over midnight is both days",
  appointmentOnDay({ start: { at: `2026-12-02T22:00:00+01:00[${B}]` }, end: { at: `2026-12-03T02:00:00+01:00[${B}]` } }, "2026-12-05"),
  { start: { date: "2026-12-05" }, end: { date: "2026-12-07" } },
);
check("to another day of the month the time stays", appointmentToDay(meeting, "2026-12-09"), {
  start: { at: `2026-12-09T10:00:00+01:00[${B}]` },
  end: { at: `2026-12-09T11:30:00+01:00[${B}]` },
});
check("with the offset of the new day", appointmentToDay(meeting, "2026-07-01").start, { at: `2026-07-01T10:00:00+02:00[${B}]` });
check("on its own day of the month nothing", appointmentToDay(meeting, "2026-12-02"), null);
check("whole days move as a whole", appointmentToDay(holiday, "2026-12-30"), { start: { date: "2026-12-30" }, end: { date: "2027-01-02" } });
check("stretched to the next step", appointmentStretched(meeting, 50), { start: meeting.start, end: { at: `2026-12-02T10:45:00+01:00[${B}]` } });
check("at least a step", appointmentStretched(meeting, 3).end, { at: `2026-12-02T10:15:00+01:00[${B}]` });
check("to its own length nothing", appointmentStretched(meeting, 92), null);
check("a whole day has no edge", appointmentStretched(holiday, 60), null);

// --- "All" of a series: the series' own start moves (ADR 0068 §4) ---------

const series = { start: { at: `2026-11-04T10:00:00+01:00[${B}]` }, end: { at: `2026-11-04T11:00:00+01:00[${B}]` } };
const fifth = { start: { at: `2026-12-02T10:00:00+01:00[${B}]` }, end: { at: `2026-12-02T11:00:00+01:00[${B}]` } };
check(
  "the fifth an hour later moves the first an hour later, not to the fifth's day",
  seriesTimes(series, fifth, { start: { at: `2026-12-02T11:00:00+01:00[${B}]` }, end: { at: `2026-12-02T12:30:00+01:00[${B}]` } }),
  { start: { at: `2026-11-04T11:00:00+01:00[${B}]` }, end: { at: `2026-11-04T12:30:00+01:00[${B}]` } },
);
check(
  "a day later moves the series a day",
  seriesTimes(series, fifth, appointmentToDay(fifth, "2026-12-03")),
  { start: { at: `2026-11-05T10:00:00+01:00[${B}]` }, end: { at: `2026-11-05T11:00:00+01:00[${B}]` } },
);
const summer = { start: { at: `2026-10-07T10:00:00+02:00[${B}]` }, end: { at: `2026-10-07T11:00:00+02:00[${B}]` } };
check(
  "on the clock across the change of the offset",
  seriesTimes(summer, fifth, { start: { at: `2026-12-02T09:00:00+01:00[${B}]` }, end: { at: `2026-12-02T10:00:00+01:00[${B}]` } }),
  { start: { at: `2026-10-07T09:00:00+02:00[${B}]` }, end: { at: `2026-10-07T10:00:00+02:00[${B}]` } },
);
check(
  "onto the band: the series' day becomes a whole one",
  seriesTimes(series, fifth, appointmentOnDay(fifth, "2026-12-04")),
  { start: { date: "2026-11-06" }, end: { date: "2026-11-07" } },
);
const days = { start: { date: "2026-11-04" }, end: { date: "2026-11-05" } };
check(
  "whole days into the grid: the series' day at that time",
  seriesTimes(days, { start: { date: "2026-12-02" }, end: { date: "2026-12-03" } }, { start: { at: `2026-12-02T09:00:00+01:00[${B}]` }, end: { at: `2026-12-02T10:00:00+01:00[${B}]` } }),
  { start: { at: `2026-11-04T09:00:00+01:00[${B}]` }, end: { at: `2026-11-04T10:00:00+01:00[${B}]` } },
);
check(
  "stretched: the series keeps its start and gets the length",
  seriesTimes(series, fifth, appointmentStretched(fifth, 45)),
  { start: { at: `2026-11-04T10:00:00+01:00[${B}]` }, end: { at: `2026-11-04T10:45:00+01:00[${B}]` } },
);
check("the first occurrence is the series itself", seriesTimes(series, series, appointmentAt(series, "2026-11-04", 12 * 60, B)), appointmentAt(series, "2026-11-04", 12 * 60, B));

if (checked < 80) {
  console.error(`only ${checked} checks: the file is not what it should be`);
  process.exit(1);
}
if (failed) {
  console.error(`${failed} of ${checked} failed`);
  process.exit(1);
}
console.log(`calendardrop: ${checked} checks ok`);
