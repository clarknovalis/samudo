// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The calendar view of web/lib/calendar.js: which days it shows as the
// date changes under an open page. Run by `make check` with node, no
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

const { calendarChoice, setCalendarChoice, shownDays } = await import(new URL("web/lib/calendar.js", root));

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

if (failed) {
  console.error(`${failed} of ${checked} failed`);
  process.exit(1);
}
console.log(`calendar: ${checked} checks ok`);
