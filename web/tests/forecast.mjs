// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The order of a day of Forecast (web/lib/forecast.js, ADR 0047 §10): a
// task with a time stands among the appointments. Run by `make check`
// with node, no packages.

const root = new URL("../../", import.meta.url);
const { appointmentsOn, dayOrder, placedBy, runs } = await import(new URL("web/lib/forecast.js", root));

let failed = 0;
const same = (what, got, want) => {
  if (JSON.stringify(got) !== JSON.stringify(want)) {
    failed += 1;
    console.error(`not ok  ${what}: ${JSON.stringify(got)}, want ${JSON.stringify(want)}`);
  }
};

const berlin = (time) => `2026-11-09T${time}:00+01:00[Europe/Berlin]`;
const appointment = (title, start) => ({ title, start });
const row = (title, at, task = {}) => ({ why: "planned", ...(at ? { at } : {}), status: { task: { title, ...task } } });
const names = (lines) => lines.map((l) => (l.appointment ? `A ${l.appointment.title}` : `T ${l.row.status.task.title}`));

const appointments = [
  appointment("Urlaub", { date: "2026-11-09" }),
  appointment("Früh", { at: berlin("09:00") }),
  appointment("Chor", { at: berlin("14:00") }),
];
// As the server gives them: with a time first, by that time.
const rows = [
  row("Mittag", berlin("13:00")),
  // The same instant as Chor, written in another zone.
  row("Mit Chor", "2026-11-09T13:00:00+00:00[UTC]"),
  row("Abend", berlin("16:00")),
  row("Irgendwann", null),
  row("Auch", null),
];
const lines = dayOrder(appointments, rows);
same("a day runs from whole days through the times to the rest", names(lines), [
  "A Urlaub",
  "A Früh",
  "T Mittag",
  "A Chor",
  "T Mit Chor",
  "T Abend",
  "T Irgendwann",
  "T Auch",
]);
same("without a time it is appointments, then tasks", names(dayOrder(appointments, rows.slice(3))), [
  "A Urlaub",
  "A Früh",
  "A Chor",
  "T Irgendwann",
  "T Auch",
]);
same("nothing gives nothing", dayOrder(), []);
same(
  "each kind keeps lists of its own",
  runs(lines).map((run) => (run.appointments ? ["A", run.appointments.length] : ["T", run.rows.length])),
  [
    ["A", 2],
    ["T", 1],
    ["A", 1],
    ["T", 4],
  ],
);

// Which time placed a row: the planned one where both are on the day.
same("no time, no place", placedBy(row("x", null)), null);
same("planned", placedBy(row("x", berlin("13:00"), { planned: { at: berlin("13:00") }, due: { at: berlin("18:00") } })), "planned");
same("due", placedBy(row("x", berlin("18:00"), { planned: { date: "2026-11-09" }, due: { at: berlin("18:00") } })), "due");
same("planned on another day", placedBy(row("x", berlin("18:00"), { planned: { at: "2026-11-08T15:00:00+01:00[Europe/Berlin]" }, due: { at: berlin("18:00") } })), "due");

// Today takes the appointments of its day out of Forecast's sections.
const sections = [
  { section: "overdue", rows: [] },
  { section: "day", date: "2026-11-09", rows: [], appointments },
  { section: "day", date: "2026-11-10", rows: [] },
];
same("the day's appointments", appointmentsOn(sections, "2026-11-09").map((a) => a.title), ["Urlaub", "Früh", "Chor"]);
same("a day without any", appointmentsOn(sections, "2026-11-10"), []);
same("a day Forecast does not have", appointmentsOn(sections, "2026-11-11"), []);

if (failed) process.exit(1);
console.log("ok   a day of forecast in its order");
