// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The calendar view of web/lib/calendar.js: which days it shows as the
// date changes under an open page, and which tasks the switch for the due
// ones adds as blocks, bars and lines. Run by `make check` with node, no
// packages. Synthetic data.

const root = new URL("../../", import.meta.url);

// A clock the test sets: `new Date()` without arguments is `now`.
const RealDate = Date;
let now = "2026-11-30T10:00:00";
globalThis.Date = class extends RealDate {
  constructor(...args) {
    if (args.length) super(...args);
    else super(now);
  }
  static now() {
    return new RealDate(now).getTime();
  }
};

const { calendarChoice, linesByDay, setCalendarChoice, shownDays, taskBars, taskBlocks } = await import(new URL("web/lib/calendar.js", root));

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

// A page loaded on Monday and still open on Tuesday showed Monday in the
// day view, while the week had Tuesday in it anyway.
setCalendarChoice({ mode: "day" });
check("the day view starts today", shownDays(), ["2026-11-30"]);
now = "2026-12-01T09:00:00";
check("and follows the date overnight", shownDays(), ["2026-12-01"]);
check("today is no day in the address", calendarChoice().day, null);

setCalendarChoice({ day: "2026-12-03" });
now = "2026-12-02T09:00:00";
check("a day chosen stays", shownDays(), ["2026-12-03"]);
// "Today" in the toolbar chooses today's date, which follows again.
setCalendarChoice({ day: "2026-12-02" });
check("today chosen is no day in the address", calendarChoice().day, null);
now = "2026-12-04T09:00:00";
check("and follows again", shownDays(), ["2026-12-04"]);

setCalendarChoice({ mode: "week" });
now = "2026-12-07T09:00:00";
check("the week follows as well", shownDays()[0], "2026-12-07");

// --- Tasks by their due date ---------------------------------------------

const task = (title, fields) => ({ due: "none", task: { id: title, title, ...fields } });
const at = (day, time) => ({ at: `${day}T${time}:00+01:00[Europe/Berlin]` });
const statuses = [
  task("both at once", { planned: at("2026-12-01", "14:30"), due: at("2026-12-01", "14:30") }),
  task("due after the block", { planned: at("2026-12-01", "09:00"), estimate: "PT1H", due: at("2026-12-01", "10:00") }),
  task("only due", { due: at("2026-12-02", "16:00") }),
  task("done", { due: at("2026-12-02", "17:00"), completed_at: "2026-12-01T08:00:00Z" }),
  task("dropped", { planned: at("2026-12-01", "08:00"), due: at("2026-12-01", "08:00"), dropped_at: "2026-12-01T08:00:00Z" }),
  task("whole days", { planned: { date: "2026-12-01" }, due: { date: "2026-12-01" } }),
  task("planned, due later", { planned: { date: "2026-12-01" }, due: { date: "2026-12-03" } }),
  { due: "overdue", task: { id: "late", title: "late", due: { date: "2026-11-30" } } },
];
const brief = (b) => [b.status.task.title, b.deadline ? "deadline" : "planned", b.due ? "due" : ""].join(" ").trim();

check("without the switch only what is planned at a time", taskBlocks(statuses).map(brief), ["both at once planned", "due after the block planned"]);
check("with it: a due time in the planned block marks it, another is a block of its own", taskBlocks(statuses, true).map(brief), [
  "both at once planned due",
  "due after the block planned",
  "due after the block deadline due",
  "only due deadline due",
]);
const deadline = taskBlocks(statuses, true)[3];
check("a deadline has no length", deadline.end.getTime() - deadline.start.getTime(), 0);

const week = ["2026-11-30", "2026-12-01", "2026-12-02", "2026-12-03"];
check("the band: one bar a task and day", taskBars(statuses, week).map((b) => `${week[b.at]} ${brief(b)}`), [
  "2026-11-30 late deadline due",
  "2026-12-01 planned, due later planned",
  "2026-12-01 whole days planned due",
  "2026-12-03 planned, due later deadline due",
]);

const titles = (lines, day) => lines.get(day).map((l) => `${l.when ?? "day"} ${brief(l)}`);
// The test runs in whatever zone the machine has: the day and the clock of
// a time are read as the page reads them.
const clockOf = (when) => {
  const d = new RealDate(when.at.replace(/\[[^\]]*\]$/, ""));
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};
const plain = linesByDay([], statuses, week);
check("lines without the switch: planned only", [...plain.values()].flat().map((l) => l.status.task.title).sort(), [
  "both at once",
  "due after the block",
  "planned, due later",
  "whole days",
]);
const withDue = linesByDay([], statuses, week, true);
check("lines with it: the overdue one on its day", titles(withDue, "2026-11-30"), ["day late deadline due"]);
check("planned and due on one day is one line", titles(withDue, "2026-12-01").filter((t) => t.includes("whole days") || t.includes("both at once")), [
  "day whole days planned due",
  `${clockOf(statuses[0].task.planned)} both at once planned due`,
]);
const early = withDue.get("2026-12-01").find((l) => l.status.task.title === "due after the block");
check("a due time other than the planned one is said on the line", [early.when, early.dueWhen], [clockOf(statuses[1].task.planned), clockOf(statuses[1].task.due)]);
check("the same time is not said twice", withDue.get("2026-12-01").find((l) => l.status.task.title === "both at once").dueWhen, null);
check("due on another day is a line there", titles(withDue, "2026-12-03"), ["day planned, due later deadline due"]);
check("a closed task is not due", [...withDue.values()].flat().some((l) => ["done", "dropped"].includes(l.status.task.title)), false);

if (failed) {
  console.error(`${failed} of ${checked} failed`);
  process.exit(1);
}
console.log(`calendar: ${checked} checks ok`);
