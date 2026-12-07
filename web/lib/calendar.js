// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The calendar view (ADR 0047 §11): a day or a week, hours as a grid, a
// band of whole days above it. Appointments in their calendar's colour and
// tasks planned at a time as blocks; a switch adds the tasks due at a time
// and, in the band, those planned or due on a whole day. A click on a free place makes a new
// appointment of an hour there, a click on a free place of the band one
// over the whole day (ADR 0068 §11); the sheet is in appointment.js.
// A month of six weeks and a list of the coming days (ADR 0100 §5–7) show
// the same occurrences as lines, a day at a time.
//
// With the switch „Aufgaben“ a strip of tasks stands left of it (ADR 0152):
// what is dropped into the hours is planned then, in the band or on a day
// of the month for that day, back on the strip no longer. What a drop
// writes is decided by calendardrop.js.
//
// list.js hands in what it has (`drawCalendar(node, ctx)`):
//   statuses(view)   the tasks of a source, flat
//   compare(view)    their order there
//   sourceTitle(view)
//   lead(status), lines(task), rowClick(event, id), visit(id)
//   rowDrag(id), draggedTasks(), forgetDrag()   the drag of bulk.js
//
// The occurrences come from `GET /appointments`, unfolded by samu-core
// (ADR 0047 §5); nothing here computes a repetition. Times are drawn in
// this browser's zone, as Forecast draws them.

import { api, change, together } from "./api.js";
import { RANGES, clock, dayOfDate, inSeries, instant, movable as canMove, moveAppointment, startNew, tinted, writableCalendars } from "./appointment.js";
import { appointmentAt, appointmentOnDay, appointmentStretched, appointmentToDay, dropAt, dropBack, dropOnDay, lengthOf, minuteAt, moveToDay, resized, snap, STEP, sourceKey, sourceOf, sources, spanOf, stripShows, timeboxBlocks } from "./calendardrop.js";
import { el, replace } from "./dom.js";
import { isOpen, state, statusOf, update } from "./state.js";
import { keepStrip, resizer, strip, stripFolded, widthOf } from "./strip.js";
import { gradient, lines as sunLines, phases, sunDays, timeline } from "./sun.js";
import { blockDialog, boxOccurrences, deleteBlock, editBlock, fitsRule, isTemplate, moveOccurrence, newBlock, skipOccurrence } from "./timeboxes.js";
import { addDays, shortDay, today } from "./words.js";
import { locale, tr } from "./i18n.js";
import { calendarShown } from "./panes.js";

// Pixels per hour; the CSS reads the same number through --hour.
const HOUR = 44;
// A block is drawn at least this long, so a short one stays readable and
// counts as overlapping what it covers on screen.
const SHORTEST = 25;

// Day, week, month or list, this browser only. The day shown is today
// until another one is chosen: `day` null follows the date, so a page left
// open overnight shows the new day and not the one it was loaded on.
function stored() {
  try {
    return JSON.parse(localStorage.getItem("samu.calendar")) ?? {};
  } catch {
    return {};
  }
}
const narrow = () => typeof window !== "undefined" && window.innerWidth < 800;
const MODES = ["day", "week", "month", "list"];
// Days the list shows at first, and again with each „Mehr“ (ADR 0100 §6).
const LIST_DAYS = 30;
let choice = {
  mode: MODES.includes(stored().mode) ? stored().mode : narrow() ? "day" : "week",
  day: null,
  listDays: LIST_DAYS,
  // Tasks by their due date as well, and those of a whole day in the band.
  due: stored().due === true,
  // The strip of tasks beside the grid, and where its tasks come from
  // (ADR 0152 §1, §2).
  strip: stored().strip === true,
  source: typeof stored().source === "string" ? stored().source : null,
};
const shownDay = () => choice.day ?? today();

function choose(patch) {
  choice = { ...choice, ...patch };
  if (choice.day === today()) choice.day = null;
  if (patch.mode) choice.listDays = LIST_DAYS;
  try {
    localStorage.setItem("samu.calendar", JSON.stringify({ mode: choice.mode, due: choice.due, strip: choice.strip, source: choice.source }));
  } catch {
    // Private mode: the choice lasts as long as the page.
  }
  update({});
}

// Whether the strip of tasks is switched on, and the day `p` fills in
// for what is picked there (ADR 0152 §5): the day shown, which in a week
// or a month is today until another one is chosen.
export const stripShown = () => choice.strip;
export const plannedDay = () => shownDay();

// What the calendar shows, for the address (ADR 0075 §7): the day null
// when it is today.
export function calendarChoice() {
  return { mode: choice.mode, day: choice.day };
}

// The same from an address; what is missing stays.
export function setCalendarChoice({ mode = null, day = null }) {
  const patch = {};
  if (MODES.includes(mode)) patch.mode = mode;
  if (day) patch.day = day;
  if (Object.keys(patch).length) choose(patch);
}

// Monday of the week a day is in.
function monday(day) {
  const weekday = (new Date(`${day}T12:00:00`).getDay() + 6) % 7;
  return addDays(day, -weekday);
}

// The first of the month a day is in.
const firstOfMonth = (day) => `${day.slice(0, 8)}01`;

// The same day of another month, as near as that month has it; the
// arrows of the month step with it.
export function addMonths(day, months) {
  const [y, m] = [Number(day.slice(0, 4)), Number(day.slice(5, 7)) - 1 + months];
  const year = y + Math.floor(m / 12);
  const month = ((m % 12) + 12) % 12;
  const last = new Date(year, month + 1, 0).getDate();
  const date = Math.min(Number(day.slice(8, 10)), last);
  return `${year}-${pad(month + 1)}-${pad(date)}`;
}

const span = (first, length) => Array.from({ length }, (_, i) => addDays(first, i));

export function shownDays() {
  switch (choice.mode) {
    case "day":
      return [shownDay()];
    // Six weeks from the Monday before the first (ADR 0100 §5).
    case "month":
      return span(monday(firstOfMonth(shownDay())), 42);
    // From today on, always (§6).
    case "list":
      return span(today(), choice.listDays);
    default:
      return span(monday(shownDay()), 7);
  }
}

// --- Time on the wire ---------------------------------------------------

const pad = (n) => String(n).padStart(2, "0");

// The local start of a day as a Date.
const midnight = (day) => new Date(`${day}T00:00:00`);

// --- What is drawn --------------------------------------------------------

// The occurrences of the days shown, asked once per days and scope, and
// again after a sync brought new appointments or calendars.
let fetched = { key: null, data: null, error: null, for: null };
function occurrences(from, to) {
  const key = JSON.stringify([from, to, state.scope]);
  const current = [state.appointments, state.calendars];
  if (fetched.key === key && fetched.for?.every((x, i) => x === current[i])) return fetched;
  fetched = { key, data: fetched.key === key ? fetched.data : null, error: null, for: current };
  const asked = fetched;
  api
    .appointments(from, to, state.scope)
    .then((data) => {
      asked.data = data;
      if (fetched === asked) update({});
    })
    .catch((error) => {
      asked.error = error.message;
      if (fetched === asked) update({});
    });
  return fetched;
}

// Tasks at a time, as [start, end) with their status: those planned at a
// time always (ADR 0047 §11), and with `due` the open ones due at a time,
// as a block without length. A due time inside the task's own planned
// block marks that block instead of standing next to it.
export function taskBlocks(statuses, due = false) {
  const blocks = [];
  for (const status of statuses) {
    const task = status.task;
    if (task.dropped_at) continue;
    let planned = null;
    const start = task.planned?.at ? instant(task.planned.at) : null;
    if (start && !Number.isNaN(start.getTime())) {
      const length = lengthOf(task);
      planned = { kind: "task", status, start, end: new Date(start.getTime() + length * 60000), due: false };
      blocks.push(planned);
    }
    if (!due || !task.due?.at || !isOpen(task)) continue;
    const at = instant(task.due.at);
    if (Number.isNaN(at.getTime())) continue;
    if (planned && at >= planned.start && at < planned.end) planned.due = true;
    else blocks.push({ kind: "task", status, start: at, end: at, due: true, deadline: true });
  }
  return blocks;
}

// Tasks of a whole day for the band, shown together with the due ones:
// planned for a day shown, or open and due on it. A task planned and due
// on the same day is one bar.
export function taskBars(statuses, days) {
  const bars = [];
  for (const status of statuses) {
    const task = status.task;
    if (task.dropped_at) continue;
    const planned = task.planned?.date ? days.indexOf(task.planned.date) : -1;
    const due = task.due?.date && isOpen(task) ? days.indexOf(task.due.date) : -1;
    if (planned >= 0) bars.push({ status, at: planned, due: due === planned });
    if (due >= 0 && due !== planned) bars.push({ status, at: due, due: true, deadline: true });
  }
  return bars.sort((x, y) => x.at - y.at || (x.status.task.title ?? "").localeCompare(y.status.task.title ?? ""));
}

// Appointments at a time as blocks; whole days go to the band.
function timedAppointments(list) {
  const blocks = [];
  for (const a of list) {
    if (!a.start.at || a.status === "cancelled") continue;
    const start = instant(a.start.at);
    const end = a.end?.at ? instant(a.end.at) : start;
    blocks.push({ kind: "appointment", occurrence: a, start, end: end < start ? start : end });
  }
  return blocks;
}

// A block's part on one day, in minutes from midnight, or null.
function onDay(block, day) {
  const from = midnight(day);
  const to = midnight(addDays(day, 1));
  const zeroLength = block.end.getTime() === block.start.getTime();
  if (block.start >= to || (zeroLength ? block.start < from : block.end <= from)) return null;
  const top = block.start <= from ? 0 : block.start.getHours() * 60 + block.start.getMinutes();
  const bottom = block.end >= to ? 24 * 60 : block.end.getHours() * 60 + block.end.getMinutes();
  return { ...block, top, bottom: Math.max(bottom, top + SHORTEST), continued: block.start < from };
}

// Side by side where blocks overlap: each gets a lane, and every block of
// a run of overlapping ones shares the run's number of lanes.
export function lanes(parts) {
  const sorted = [...parts].sort((a, b) => a.top - b.top || b.bottom - a.bottom);
  let run = [];
  let runEnd = -1;
  let ends = [];
  const close = () => {
    for (const part of run) part.lanes = ends.length;
    run = [];
    ends = [];
  };
  for (const part of sorted) {
    if (part.top >= runEnd) {
      close();
      runEnd = -1;
    }
    let lane = ends.findIndex((end) => end <= part.top);
    if (lane < 0) {
      lane = ends.length;
      ends.push(part.bottom);
    } else ends[lane] = part.bottom;
    part.lane = lane;
    run.push(part);
    runEnd = Math.max(runEnd, part.bottom);
  }
  close();
  return sorted;
}

// Whole-day appointments over the days shown: first and last column,
// `end` excluded as in iCalendar (ADR 0047 §4).
function bandBars(list, days) {
  const first = days[0];
  const last = days[days.length - 1];
  const bars = [];
  for (const a of list) {
    if (!a.start.date || a.status === "cancelled") continue;
    const start = a.start.date;
    const end = a.end?.date && a.end.date > start ? addDays(a.end.date, -1) : start;
    if (end < first || start > last) continue;
    const from = start < first ? 0 : days.indexOf(start);
    const to = end > last ? days.length - 1 : days.indexOf(end);
    bars.push({ occurrence: a, from, to, cutBefore: start < first, cutAfter: end > last });
  }
  return bars.sort((x, y) => x.from - y.from || y.to - y.from - (x.to - x.from));
}

// --- A day as lines (month and list) -----------------------------------------

// The local days an occurrence lies on: whole days up to the day before
// `end` (iCalendar), times from the day of their start to the day of their
// end, an end at midnight not counting (ADR 0100 §5, as Forecast).
export function daysOf(a) {
  if (a.start.date) {
    const last = a.end?.date && a.end.date > a.start.date ? addDays(a.end.date, -1) : a.start.date;
    return { first: a.start.date, last };
  }
  const start = instant(a.start.at);
  const end = a.end?.at ? instant(a.end.at) : start;
  const first = dayOfDate(start);
  if (end <= start) return { first, last: first };
  let last = dayOfDate(end);
  if (end.getTime() === midnight(last).getTime()) last = addDays(last, -1);
  return { first, last: last < first ? first : last };
}

// The day of a task's `planned` or `due`, in this browser's zone.
function dayOf(when) {
  if (when?.date) return when.date;
  if (!when?.at) return null;
  const at = instant(when.at);
  return Number.isNaN(at.getTime()) ? null : dayOfDate(at);
}

// What lies on each day shown, as a map from day to lines: appointments
// over the whole day first, then those with a start, then the tasks
// planned on that day (ADR 0100 §5), with `due` also the open ones due on
// it; planned and due on the same day is one line. Cancelled ones are
// missing as everywhere.
export function linesByDay(list, statuses, days, due = false) {
  const lines = new Map(days.map((day) => [day, []]));
  const first = days[0];
  const last = days[days.length - 1];
  for (const a of list) {
    if (a.status === "cancelled") continue;
    const on = daysOf(a);
    if (on.last < first || on.first > last) continue;
    const start = a.start.at ? instant(a.start.at) : null;
    for (let day = on.first < first ? first : on.first; day <= on.last && day <= last; day = addDays(day, 1)) {
      const continued = day !== on.first;
      const end = a.end?.at ? instant(a.end.at) : null;
      let when = null;
      if (start && !continued) when = clock(start);
      else if (start) when = end && day === on.last && dayOfDate(end) === day ? tr("bis {day}", { day: clock(end) }) : tr("ganzer Tag");
      lines.get(day).push({ kind: "appointment", occurrence: a, day, first: on.first, allDay: !start, when, order: start && !continued ? start.getTime() : -1 });
    }
  }
  for (const status of statuses) {
    const task = status.task;
    if (task.dropped_at) continue;
    const taskLine = (when, extra) => {
      const at = when.at ? instant(when.at) : null;
      return { kind: "task", status, allDay: !at, when: at ? clock(at) : null, order: at ? at.getTime() : -1, ...extra };
    };
    const day = dayOf(task.planned);
    const planned = day && lines.has(day) ? taskLine(task.planned, { due: false }) : null;
    if (planned) lines.get(day).push(planned);
    if (!due || !isOpen(task)) continue;
    const dueDay = dayOf(task.due);
    if (!dueDay || !lines.has(dueDay)) continue;
    const deadline = taskLine(task.due, { due: true, deadline: true });
    if (!planned || dueDay !== day) lines.get(dueDay).push(deadline);
    // One line where it is planned; a due time other than that is said.
    else Object.assign(planned, { due: true, dueWhen: deadline.when === planned.when ? null : deadline.when });
  }
  const rank = (line) => (line.kind === "task" ? 2 : line.allDay ? 0 : 1);
  for (const day of days) {
    lines.get(day).sort((x, y) => rank(x) - rank(y) || x.order - y.order || titleOf(x).localeCompare(titleOf(y)));
  }
  return lines;
}

const titleOf = (line) => (line.kind === "task" ? line.status.task.title : line.occurrence.title) ?? "";

// How a task's block, bar or line says that it is there by its due date,
// or that the planned one is due then as well.
const dueClass = (part) => `${part.deadline ? " deadline" : ""}${part.due ? (part.status.due === "overdue" ? " due overdue" : " due") : ""}`;

// One line of a day: a button that opens the appointment or the task.
// With `drags`, in the month, a task's line can be taken to another day
// (ADR 0152 §4) and is then, like a block, no `button`.
function lineNode(line, drags = false) {
  if (line.kind === "task") {
    const task = line.status.task;
    const moves = drags && movable(line);
    return el(
      moves ? "div" : "button",
      {
        ...(moves ? { ...pressed, ...dragOf(task.id, "grid") } : { type: "button" }),
        class: `line task${dueClass(line)}${isOpen(task) ? "" : " done"}${state.selected === task.id ? " selected" : ""}`,
        // The time as well: a narrow day of the month shows only the title.
        title: [line.when, task.title].filter(Boolean).join(" "),
        onclick: (event) => {
          event.stopPropagation();
          update({ selected: task.id, appointment: null, pane: "detail" });
        },
      },
      [
        line.when ? el("span", { class: "when", text: line.when }) : null,
        el("span", { class: "what", text: `☐ ${task.title}` }),
        line.due ? el("span", { class: "why", text: [tr("fällig"), line.dueWhen].filter(Boolean).join(" ") }) : null,
      ],
    );
  }
  const a = line.occurrence;
  const moves = drags && canMove(a);
  const node = el(
    moves ? "div" : "button",
    {
      // Taken by another day than its first, it keeps that many days to it.
      ...(moves ? { ...pressed, ...appointmentDrag(a, () => ({ days: dayNumber(line.day) - dayNumber(line.first) })) } : { type: "button" }),
      class: `line appointment${line.allDay ? " allday" : ""}${a.status === "tentative" ? " tentative" : ""}${state.appointment === a ? " selected" : ""}`,
      title: [[line.when, a.title].filter(Boolean).join(" "), a.location].filter(Boolean).join(" · "),
      onclick: (event) => {
        event.stopPropagation();
        chooseAppointment(a);
      },
    },
    [
      line.when ? el("span", { class: "when", text: line.when }) : null,
      el("span", { class: "what", text: a.title }),
      a.location ? el("span", { class: "where", text: a.location }) : null,
    ],
  );
  return tinted(node, a.calendar);
}

// Lines a day of the month shows before „+N“.
const MONTH_LINES = 4;

const weekdayShort = new Intl.DateTimeFormat(locale(), { weekday: "short" });

function monthView(days, lines) {
  const month = shownDay().slice(0, 7);
  const names = days.slice(0, 7).map((day) => el("span", { class: "weekday", text: weekdayShort.format(new Date(`${day}T12:00:00`)) }));
  const cells = days.map((day) => {
    const all = lines.get(day);
    const shown = all.length > MONTH_LINES ? all.slice(0, MONTH_LINES - 1) : all;
    const rest = all.length - shown.length;
    return el(
      "div",
      {
        class: `cell${day.slice(0, 7) === month ? "" : " other"}${day === today() ? " today" : ""}${canMake() ? " makes" : ""}`,
        title: canMake() ? tr("Klick: ganztägiger Termin") : null,
        onclick: (event) => {
          if (event.target === event.currentTarget && canMake()) startNew({ day });
        },
        ...dayDrop(() => day, null, moveToDay, appointmentToDay),
      },
      [
        el("button", {
          type: "button",
          class: "date",
          title: tr("Diesen Tag zeigen"),
          text: String(Number(day.slice(8, 10))),
          onclick: () => choose({ mode: "day", day }),
        }),
        ...shown.map((line) => lineNode(line, true)),
        rest
          ? el("button", { type: "button", class: "more", title: tr("Diesen Tag zeigen"), text: `+${rest}`, onclick: () => choose({ mode: "day", day }) })
          : null,
      ],
    );
  });
  return el("div", { class: "cal-month" }, [el("div", { class: "weekdays" }, names), el("div", { class: "weeks" }, cells)]);
}

const listDay = new Intl.DateTimeFormat(locale(), { weekday: "long", day: "numeric", month: "long" });

function listView(days, lines, loading) {
  const groups = days
    .filter((day) => lines.get(day).length)
    .map((day) =>
      el("section", { class: `listday${day === today() ? " today" : ""}` }, [
        el("button", {
          type: "button",
          class: "listhead",
          title: tr("Diesen Tag zeigen"),
          text: day === today() ? `Heute, ${listDay.format(new Date(`${day}T12:00:00`))}` : listDay.format(new Date(`${day}T12:00:00`)),
          onclick: () => choose({ mode: "day", day }),
        }),
        ...lines.get(day).map((line) => lineNode(line)),
      ]),
    );
  return el("div", { class: "cal-list" }, [
    !groups.length && !loading ? el("p", { class: "empty", text: tr("Nichts in den nächsten {n} Tagen.", { n: days.length }) }) : null,
    ...groups,
    // At most 400 days are asked at once (samu-core).
    days.length + LIST_DAYS <= 400
      ? el("button", { type: "button", class: "list-more", text: tr("Mehr"), onclick: () => choose({ listDays: choice.listDays + LIST_DAYS }) })
      : null,
  ]);
}

// --- Drawing ----------------------------------------------------------------

// The time on a block: its start, or where it ends when it began on an
// earlier day.
const startWords = (part) => {
  if (!part.continued) return clock(part.start);
  return part.bottom >= 24 * 60 ? tr("ganzer Tag") : tr("bis {day}", { day: clock(part.end) });
};

const chooseAppointment = (occurrence) => update({ appointment: occurrence, selected: null, pane: "detail" });

function appointmentBlock(part) {
  const a = part.occurrence;
  const tentative = a.status === "tentative";
  // Its first day is where it is moved from; the days after only show it.
  const moves = canMove(a) && !part.continued;
  const node = el(
    moves ? "div" : "button",
    {
      ...(moves ? { ...pressed, ...appointmentDrag(a, (event) => ({ grab: grabbed(event) })) } : { type: "button" }),
      class: `block appointment${tentative ? " tentative" : ""}${state.appointment === a ? " selected" : ""}`,
      // The time as well: a narrow block shows only the title.
      title: [`${startWords(part)} ${a.title ?? ""}`.trim(), a.location].filter(Boolean).join(" · "),
      onclick: (event) => {
        // Letting go of the edge is no click on the block.
        if (!event.target.closest?.(".edge")) chooseAppointment(a);
      },
    },
    [
      el("span", { class: "when", text: startWords(part) }),
      el("span", { class: "what", text: a.title }),
      a.location ? el("span", { class: "where", text: a.location }) : null,
      // The edge only where the block ends on its day.
      moves && dayOfDate(part.end) === dayOfDate(part.start) ? edge(part, (part.end - part.start) / 60000, (length, event) => stretchAppointment(a, length, event)) : null,
    ],
  );
  return tinted(node, a.calendar);
}

// A block or bar that can be dragged is no `button`: not every browser
// lets one be dragged. It is pressed like one all the same.
const pressed = {
  role: "button",
  tabindex: "0",
  onkeydown: (event) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    event.currentTarget.click();
  },
};

// Whether a task's block or bar can be moved (ADR 0152 §4): it stands
// where the task is planned, not where it is due, and the task is open.
const movable = (part) => Boolean(hands) && !part.deadline && isOpen(part.status.task);

// The lower edge of a block, dragged: the block follows on the grid and
// says when it ends; let go, `write(length, event)` writes the length
// that `start` was and says whether it does.
function edge(part, start, write) {
  return el("div", {
    class: "edge",
    "aria-hidden": "true",
    title: tr("Ziehen: Dauer"),
    onpointerdown: (event) => {
      event.preventDefault();
      event.stopPropagation();
      const handle = event.currentTarget;
      const block = handle.parentNode;
      const when = block.querySelector(".when");
      const words = when.textContent;
      const top = block.getBoundingClientRect().top;
      let length = start;
      // The block is not to be moved while its edge is held.
      block.draggable = false;
      handle.setPointerCapture?.(event.pointerId);
      block.classList.add("resizing");
      const move = (e) => {
        length = Math.max(STEP, Math.round(minuteAt(e.clientY - top, HOUR) / STEP) * STEP);
        block.style.height = `${(Math.max(length, SHORTEST) / 60) * HOUR - 2}px`;
        block.classList.toggle("short", length < 50);
        when.textContent = `${clock(part.start)}–${clock(new Date(part.start.getTime() + length * 60000))}`;
      };
      const up = (e) => {
        handle.removeEventListener("pointermove", move);
        handle.removeEventListener("pointerup", up);
        handle.removeEventListener("pointercancel", up);
        block.draggable = true;
        block.classList.remove("resizing");
        if (!(e.type === "pointerup" && length !== start && write(length, e))) {
          when.textContent = words;
          update({});
        }
      };
      handle.addEventListener("pointermove", move);
      handle.addEventListener("pointerup", up);
      handle.addEventListener("pointercancel", up);
    },
  });
}

function taskBlock(part) {
  const task = part.status.task;
  const moves = movable(part);
  return el(
    moves ? "div" : "button",
    {
      ...(moves ? { ...pressed, ...dragOf(task.id, "grid", part) } : { type: "button" }),
      class: `block task${dueClass(part)}${isOpen(task) ? "" : " done"}${state.selected === task.id ? " selected" : ""}`,
      title: `${startWords(part)} ${task.title ?? ""}`.trim(),
      onclick: (event) => {
        // Letting go of the edge is no click on the block.
        if (event.target.closest?.(".edge")) return;
        update({ selected: task.id, appointment: null, pane: "detail" });
      },
    },
    [
      el("span", { class: "when", text: startWords(part) }),
      part.due ? el("span", { class: "why", text: tr("fällig") }) : null,
      // The box stands with the title: a narrow block drops the time.
      el("span", { class: "what", text: part.deadline ? task.title : `☐ ${task.title ?? ""}` }),
      moves && !part.continued ? edge(part, lengthOf(task), (length) => stretchTask(task, length)) : null,
    ],
  );
}

function place(node, part) {
  node.style.top = `${(part.top / 60) * HOUR}px`;
  node.style.height = `${((part.bottom - part.top) / 60) * HOUR - 2}px`;
  node.style.left = `calc(${(part.lane / part.lanes) * 100}% + 2px)`;
  node.style.width = `calc(${100 / part.lanes}% - 4px)`;
  // Too short for two lines: time and title side by side.
  if (part.bottom - part.top < 50) node.classList.add("short");
  return node;
}

// The band of a timebox (ADR 0157 §3, §9): tinted in its colour behind
// the blocks, its title and times at the top. It takes no lane and lets
// clicks and drops through to the column. Its title opens a menu (the
// strip's source, edit, skip or delete) and is dragged to move the
// occurrence; its lower edge stretches it. A template's occurrence moved
// or stretched becomes a block of its own for that day.
function timeboxBand(part) {
  const box = part.timebox;
  const length = Math.round((part.end - part.start) / 60000);
  const node = el("div", { class: `tbox${isTemplate(box) ? "" : " tblock"}`, "data-color": box.color ?? null }, [
    part.continued
      ? null
      : el("button", {
          type: "button",
          class: "tbox-title",
          title: `${box.title} ${clock(part.start)}–${clock(part.end)} · ${tr("Klicken: Menü; ziehen: verschieben")}`,
          draggable: "true",
          onclick: (event) => {
            event.stopPropagation();
            bandMenu(part, event.clientX, event.clientY);
          },
          ondragstart: (event) => {
            event.stopPropagation();
            event.dataTransfer.effectAllowed = "move";
            event.dataTransfer.setData("text/plain", box.title ?? "");
            movingBox = { part, grab: Math.max(0, minuteAt(event.clientY - event.currentTarget.parentNode.getBoundingClientRect().top, HOUR)) };
            grab = movingBox.grab;
            from = "timebox";
          },
          ondragend: () => {
            movingBox = null;
            from = null;
            grab = 0;
            unghost();
          },
        }, [el("span", { text: box.title }), " ", el("span", { class: "when", text: `${clock(part.start)}–${clock(part.end)}` })]),
    part.continued ? null : edge(part, length, (minutes) => {
      moveOccurrence(box, part.start, { start: part.start, end: new Date(part.start.getTime() + minutes * 60000) });
      return true;
    }),
  ]);
  node.style.top = `${(part.top / 60) * HOUR}px`;
  node.style.height = `${((part.bottom - part.top) / 60) * HOUR}px`;
  return node;
}

// The occurrence of a timebox being dragged by its title: { part, grab }.
let movingBox = null;
// The bands of the days drawn, for the word when a drop misses a rule.
let drawnBands = [];

// The menu of a band's title.
function bandMenu(part, x, y) {
  const box = part.timebox;
  const items = [
    [tr("Als Quelle der Leiste"), () => choose({ strip: true, source: sourceKey({ kind: "timebox", timebox: box.id }) })],
    isTemplate(box) ? null : [tr("Bearbeiten …"), () => editBlock(box.id)],
    isTemplate(box) ? [tr("Diesmal auslassen"), () => skipOccurrence(box, part.start)] : null,
    isTemplate(box) ? null : [box.template ? tr("Wieder wie die Vorlage") : tr("Block löschen"), () => deleteBlock(box)],
  ].filter(Boolean);
  const menu = el("div", { class: "menu range-menu" }, el("ul", { role: "menu" }, [
    el("li", { class: "head", text: box.title }),
    ...items.map(([text, act]) => el("li", { role: "menuitem", text, onclick: () => { done(); act(); } })),
  ]));
  const outside = (event) => {
    if (!menu.contains(event.target)) done();
  };
  const key = (event) => {
    if (event.key === "Escape") done();
  };
  function done() {
    window.removeEventListener("pointerdown", outside, true);
    window.removeEventListener("keydown", key, true);
    menu.remove();
  }
  document.body.append(menu);
  menu.style.left = `${Math.max(4, Math.min(x, window.innerWidth - menu.offsetWidth - 4))}px`;
  menu.style.top = `${Math.max(4, Math.min(y, window.innerHeight - menu.offsetHeight - 4))}px`;
  window.addEventListener("pointerdown", outside, true);
  window.addEventListener("keydown", key, true);
}

// A day's minute as a Date in this browser, as the grid draws it.
const dayMinute = (day, minute) => new Date(`${day}T${pad(Math.floor(minute / 60))}:${pad(minute % 60)}:00`);

// After tasks were dropped at `at`: a word for each block whose rule one
// of them misses. The drop stands; the rule only filters (ADR 0157 §9).
function ruleWord(tasks, at) {
  const into = drawnBands.filter((b) => b.start <= at && at < b.end);
  for (const band of into) {
    const off = tasks.filter((t) => {
      const status = statusOf(t.id);
      return status && !fitsRule(band.timebox, status);
    });
    if (off.length) {
      update({ message: tr("„{task}“ passt nicht zur Regel von „{box}“", { task: off[0].title, box: band.timebox.title }) });
      return;
    }
  }
}

// A fine line at sunrise and at sunset (ADR 0158 §3), behind everything.
const sunLine = (line) =>
  el("div", { class: `sunline ${line.key}`, "aria-hidden": "true", style: `top: ${(line.minute / 60) * HOUR}px` });

function column(day, blocks, bands = [], sun = []) {
  const parts = lanes(blocks.map((b) => onDay(b, day)).filter(Boolean));
  const children = [
    ...sunLines(sun, day).map(sunLine),
    ...bands.map((b) => onDay(b, day)).filter(Boolean).map(timeboxBand),
    ...parts.map((part) => place(part.kind === "task" ? taskBlock(part) : appointmentBlock(part), part)),
  ];
  if (day === today()) {
    const now = new Date();
    const line = el("div", { class: "now", "aria-hidden": "true" });
    line.style.top = `${((now.getHours() * 60 + now.getMinutes()) / 60) * HOUR}px`;
    children.push(line);
  }
  return el("div", { class: `col${day === today() ? " today" : ""}${canMake() || drawing ? " makes" : ""}`, onclick: (event) => makeAt(event, day), ...timeDrop(day) }, children);
}

// A task's block stretched: the field its length comes from.
function stretchTask(task, length) {
  const written = resized(task, length);
  if (written) send([written]);
  return Boolean(written);
}

// --- Moving appointments (ADR 0068 §11, ADR 0152 §4) -------------------------

const DAY_MS = 24 * 60 * 60000;
const dayNumber = (day) => Date.UTC(Number(day.slice(0, 4)), Number(day.slice(5, 7)) - 1, Number(day.slice(8, 10))) / DAY_MS;

// The appointment being dragged: { occurrence, grab, days }, with grab the
// minutes below its start and days the days after its first where it was
// taken hold of. Null when none is.
let moving = null;
// While a series asks which of its occurrences: the ghost stays.
let asking = false;

// How far below a block's top the pointer took hold of it, in minutes.
const grabbed = (event) => Math.max(0, minuteAt(event.clientY - event.currentTarget.getBoundingClientRect().top, HOUR));

// What makes an appointment's block, bar or line something to drag;
// `hold(event)` says where it was taken hold of.
function appointmentDrag(occurrence, hold) {
  return {
    draggable: "true",
    ondragstart: (event) => {
      event.stopPropagation();
      event.dataTransfer.effectAllowed = "move";
      // Firefox drags nothing without data.
      event.dataTransfer.setData("text/plain", occurrence.title ?? "");
      moving = { occurrence, grab: 0, days: 0, ...hold(event) };
      grab = moving.grab;
      from = "appointment";
    },
    ondragend: () => {
      moving = null;
      from = null;
      grab = 0;
      if (!asking) unghost();
    },
  };
}

// An appointment's length in minutes as the grid draws it: one of whole
// days becomes an hour there.
function minutesOf(o) {
  if (!o.start.at || !o.end?.at) return o.start.at ? 0 : 60;
  return Math.max(0, (instant(o.end.at) - instant(o.start.at)) / 60000);
}

// Ends a drag of an appointment at a drop: the occurrence, or null.
function takenAppointment(event) {
  const o = moving?.occurrence;
  if (!o) return null;
  event.preventDefault();
  event.stopPropagation();
  moving = null;
  from = null;
  grab = 0;
  return o;
}

// Writes the new times of an occurrence; one of a series first asks which
// occurrences at the place it was let go, and Esc takes the move back.
async function putAppointment(occurrence, times, event) {
  if (!times) {
    unghost();
    return;
  }
  let range = "all";
  if (inSeries(occurrence)) {
    asking = true;
    range = await askRange(event.clientX, event.clientY);
    asking = false;
    if (!range) {
      unghost();
      update({});
      return;
    }
  }
  await together(() => moveAppointment(occurrence, times, range));
}

function stretchAppointment(occurrence, length, event) {
  const times = appointmentStretched(occurrence, length);
  if (!times) return false;
  putAppointment(occurrence, times, event);
  return true;
}

// The small menu after a drop of a series' occurrence: "Only this" first
// and chosen, as in the sheet; Esc or a click elsewhere answers null.
function askRange(x, y) {
  return new Promise((resolve) => {
    let index = 0;
    const items = RANGES.map(([, text], i) =>
      el("li", { role: "menuitem", text, onpointerenter: () => show((index = i)), onclick: () => done(RANGES[i][0]) }),
    );
    const box = el("div", { class: "menu range-menu" }, el("ul", { role: "menu" }, [el("li", { class: "head", text: tr("Welche Termine der Serie?") }), ...items]));
    function show() {
      items.forEach((li, i) => li.classList.toggle("current", i === index));
    }
    function key(event) {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") return done(null);
      if (event.key === "Enter" || event.key === " ") return done(RANGES[index][0]);
      if (event.key === "ArrowDown" || event.key === "j") index = (index + 1) % items.length;
      if (event.key === "ArrowUp" || event.key === "k") index = (index + items.length - 1) % items.length;
      show();
      return null;
    }
    // A click elsewhere only closes the menu.
    function outside(event) {
      if (box.contains(event.target)) return;
      event.preventDefault();
      event.stopPropagation();
      window.addEventListener("click", swallow, { capture: true, once: true });
      done(null);
    }
    function swallow(event) {
      event.preventDefault();
      event.stopPropagation();
    }
    function done(range) {
      window.removeEventListener("keydown", key, true);
      window.removeEventListener("pointerdown", outside, true);
      box.remove();
      resolve(range);
    }
    document.body.append(box);
    box.style.left = `${Math.max(4, Math.min(x, window.innerWidth - box.offsetWidth - 4))}px`;
    box.style.top = `${Math.max(4, Math.min(y, window.innerHeight - box.offsetHeight - 4))}px`;
    show();
    window.addEventListener("keydown", key, true);
    window.addEventListener("pointerdown", outside, true);
  });
}

// --- Dragging tasks into the day (ADR 0152 §3) -------------------------------

// What list.js handed in at the last drawing; the drag of bulk.js is in it.
let hands = null;
// The strip's tasks in the order drawn: several dropped together go into
// the grid in this order.
let stripIds = [];
// Where the drag began: only what comes out of the grid or the band is
// taken back by the strip.
let from = null;

// The tasks being dragged, open ones only, in the order of the strip.
function draggedNow() {
  const ids = hands?.draggedTasks();
  if (!ids) return null;
  const rank = (id) => {
    const i = stripIds.indexOf(id);
    return i < 0 ? stripIds.length : i;
  };
  return [...ids]
    .sort((a, b) => rank(a) - rank(b))
    .map((id) => statusOf(id)?.task)
    .filter((task) => task && isOpen(task));
}

// The block or bar that shows where a drop would land.
let ghost = null;
function unghost() {
  ghost?.remove();
  ghost = null;
  for (const node of document.querySelectorAll(".cal-frame .drop-into")) node.classList.remove("drop-into");
}

// Ends a drag at a drop: the tasks, or null when none were dragged.
function taken(event) {
  const tasks = draggedNow();
  unghost();
  if (!tasks) return null;
  event.preventDefault();
  event.stopPropagation();
  hands.forgetDrag();
  from = null;
  grab = 0;
  return tasks;
}

async function send(changes) {
  if (!changes.length) return;
  try {
    await together(() => api.write(changes.map((c) => change.set(c.id, c.field, c.value))));
  } catch (error) {
    update({ message: error.message });
  }
}

const accountZone = () => state.session?.zone || null;

// How far below its start a block was taken hold of, in minutes: it is
// moved by that place, not by its upper edge.
let grab = 0;

// What makes a row of the strip, a block or a bar something to drag.
// `part` is the block's part of a day, when it is one.
function dragOf(id, origin, part = null) {
  const row = hands.rowDrag(id);
  return {
    draggable: row.draggable,
    ondragstart: (event) => {
      row.ondragstart(event);
      from = origin;
      grab = part && !part.continued ? Math.max(0, minuteAt(event.clientY - event.currentTarget.getBoundingClientRect().top, HOUR)) : 0;
    },
    ondragend: (event) => {
      row.ondragend(event);
      from = null;
      grab = 0;
      unghost();
    },
  };
}

// The minute of a day's column where what is dragged would start, on the
// grid of a drop.
const minuteUnder = (event) => snap(minuteAt(event.clientY - event.currentTarget.getBoundingClientRect().top, HOUR) - grab);

// A day's column takes a drop at the time under the pointer; while one
// hovers, a block shows the place and the time.
function timeDrop(day) {
  return {
    ondragover: (event) => {
      const tasks = moving || movingBox ? null : draggedNow();
      if (!moving && !movingBox && !tasks?.length) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = "move";
      const minute = minuteUnder(event);
      const length = movingBox ? Math.round((movingBox.part.end - movingBox.part.start) / 60000) : moving ? minutesOf(moving.occurrence) : spanOf(tasks);
      if (ghost?.parentNode !== event.currentTarget || !ghost.classList.contains("block")) {
        unghost();
        ghost = el("div", { class: `block ${moving ? "appointment" : "task"} ghost`, "aria-hidden": "true" }, [el("span", { class: "when" }), el("span", { class: "what" })]);
        event.currentTarget.append(ghost);
      }
      ghost.style.top = `${(minute / 60) * HOUR}px`;
      ghost.style.height = `${(Math.max(length, SHORTEST) / 60) * HOUR - 2}px`;
      ghost.classList.toggle("short", length < 50);
      ghost.firstChild.textContent = `${pad(Math.floor(minute / 60))}:${pad(minute % 60)}`;
      ghost.lastChild.textContent = movingBox ? movingBox.part.timebox.title : moving ? (moving.occurrence.title ?? "") : tasks.length > 1 ? tr("{n} Aufgaben", { n: tasks.length }) : (tasks[0].title ?? "");
    },
    ondragleave: (event) => {
      if (!event.currentTarget.contains(event.relatedTarget)) unghost();
    },
    ondrop: (event) => {
      const minute = minuteUnder(event);
      if (movingBox) {
        event.preventDefault();
        event.stopPropagation();
        const { part } = movingBox;
        movingBox = null;
        from = null;
        grab = 0;
        unghost();
        const start = dayMinute(day, minute);
        moveOccurrence(part.timebox, part.start, { start, end: new Date(start.getTime() + (part.end - part.start)) });
        return;
      }
      const o = takenAppointment(event);
      if (o) return putAppointment(o, appointmentAt(o, day, minute, accountZone()), event);
      const tasks = taken(event);
      if (tasks) {
        send(dropAt(tasks, day, minute, accountZone()));
        ruleWord(tasks, dayMinute(day, minute));
      }
    },
  };
}

// A day of the month, or the band with `dayAt(event)` saying which of
// its days: a drop plans for the whole day, in the month with the time
// of day a task had (`write`).
function dayDrop(dayAt, mark = null, write = dropOnDay, writeAppointment = appointmentOnDay) {
  return {
    ondragover: (event) => {
      if (!moving && !draggedNow()?.length) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = "move";
      if (mark) mark(event);
      else event.currentTarget.classList.add("drop-into");
    },
    ondragleave: (event) => {
      if (!event.currentTarget.contains(event.relatedTarget)) unghost();
    },
    ondrop: (event) => {
      const day = dayAt(event);
      const days = moving?.days ?? 0;
      const o = takenAppointment(event);
      if (o) return putAppointment(o, writeAppointment(o, addDays(day, -days)), event);
      const tasks = taken(event);
      if (tasks) send(write(tasks, day));
    },
  };
}

// The column of the band under the pointer.
function bandIndex(event, days) {
  const box = event.currentTarget.getBoundingClientRect();
  const index = Math.floor(((event.clientX - box.left) / box.width) * days.length);
  return Math.max(0, Math.min(days.length - 1, index));
}

// The band shows a bar on the day a drop would plan for.
function bandMark(event, days) {
  if (ghost?.parentNode !== event.currentTarget) {
    unghost();
    ghost = el("div", { class: "bar task ghost", "aria-hidden": "true", text: "☐" });
    event.currentTarget.append(ghost);
  }
  ghost.style.gridColumn = `${bandIndex(event, days) + 1}`;
}

// The strip takes back what was dragged out of the grid or the band.
const backDrop = () => ({
  ondragover: (event) => {
    if (from !== "grid" || !draggedNow()?.length) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
    event.currentTarget.classList.add("drop-into");
  },
  ondragleave: (event) => {
    if (!event.currentTarget.contains(event.relatedTarget)) event.currentTarget.classList.remove("drop-into");
  },
  ondrop: (event) => {
    if (from !== "grid") return;
    const tasks = taken(event);
    if (tasks) send(dropBack(tasks));
  },
});

// --- The strip (ADR 0152 §2) --------------------------------------------------

// The strip's place in what strip.js keeps: one for the calendar.
const STRIP = ["samu.calendarstrip", "calendar"];

function stripRow(status) {
  const task = status.task;
  hands.visit(task.id);
  const classes = ["row", state.selected === task.id ? "selected" : null, state.picked.has(task.id) ? "picked" : null].filter(Boolean).join(" ");
  return el("li", { class: classes, "data-id": task.id, onclick: (event) => hands.rowClick(event, task.id), ...dragOf(task.id, "strip") }, [
    ...hands.lead(status),
    hands.lines(task),
    // Planned for a day and still here: it has no time yet.
    task.planned?.date ? el("span", { class: "meta" }, el("span", { text: `◷ ${shortDay(task.planned)}`, title: tr("Geplant") })) : null,
  ]);
}

function side() {
  const view = sourceOf(choice.source, state.perspectives, state.timeboxes);
  const statuses = hands.statuses(view).filter(stripShows).sort(hands.compare(view));
  stripIds = statuses.map((s) => s.task.id);
  const source = el(
    "select",
    {
      class: "strip-source",
      "aria-label": tr("Quelle"),
      title: tr("Woher die Aufgaben des Streifens kommen"),
      onchange: (event) => choose({ source: event.target.value }),
      // The keys of the page are not meant here.
      onkeydown: (event) => event.stopPropagation(),
    },
    sources(state.perspectives, state.timeboxes).map((v) => el("option", { value: sourceKey(v), text: hands.sourceTitle(v), selected: sourceKey(v) === sourceKey(view) || null })),
  );
  return strip(
    {
      store: STRIP[0],
      key: STRIP[1],
      title: tr("Aufgaben"),
      cls: "cal-strip",
      order: null,
      row: stripRow,
      drop: backDrop(),
      empty: tr("Nichts zu planen."),
      above: source,
    },
    statuses,
  );
}

// Whether a click on a free place makes an appointment: only with a
// calendar to write into (ADR 0068 §1).
const canMake = () => writableCalendars().length > 0;

// A click on a free place of a day's column: a new appointment of an hour
// from the half hour clicked.
// While blocks are drawn (the toolbar's „+ Block“), a block of an hour
// instead (ADR 0157 §9), opened to be named.
function makeAt(event, day) {
  if (event.target !== event.currentTarget || (!canMake() && !drawing)) return;
  const y = event.offsetY;
  const half = Math.max(0, Math.min(47, Math.floor((y / HOUR) * 2)));
  const start = new Date(`${day}T${pad(Math.floor(half / 2))}:${half % 2 ? "30" : "00"}:00`);
  if (drawing) {
    drawing = false;
    newBlock(start, new Date(start.getTime() + 3600000));
    return;
  }
  startNew({ start });
}

// Whether the next click into the grid makes a block.
let drawing = false;

// A click on a free place of the band: a new appointment over that day.
function makeAllDay(event, days) {
  if (event.target !== event.currentTarget || !canMake()) return;
  const box = event.currentTarget.getBoundingClientRect();
  const index = Math.floor(((event.clientX - box.left) / box.width) * days.length);
  const day = days[Math.max(0, Math.min(days.length - 1, index))];
  startNew({ day });
}

const monthYear = new Intl.DateTimeFormat(locale(), { month: "long", year: "numeric" });
const longDay = new Intl.DateTimeFormat(locale(), { weekday: "long", day: "numeric", month: "long", year: "numeric" });

function heading(days) {
  if (choice.mode === "month") return monthYear.format(new Date(`${shownDay().slice(0, 8)}15T12:00:00`));
  if (choice.mode === "list") return tr("Ab heute, {n} Tage", { n: days.length });
  if (days.length === 1) return longDay.format(new Date(`${days[0]}T12:00:00`));
  const first = new Date(`${days[0]}T12:00:00`);
  const last = new Date(`${days[days.length - 1]}T12:00:00`);
  const a = monthYear.format(first);
  const b = monthYear.format(last);
  return a === b ? a : `${a} – ${b}`;
}

// The day one arrow leads to: a day, a week or a month on.
function stepped(direction) {
  if (choice.mode === "month") return addMonths(shownDay(), direction);
  return addDays(shownDay(), direction * (choice.mode === "day" ? 1 : 7));
}

function toolbar(days, loading) {
  return el("div", { class: "cal-controls" }, [
    // The list always starts today; there is nothing to page through.
    choice.mode === "list"
      ? null
      : el("div", { class: "nav", role: "group", "aria-label": tr("Blättern") }, [
          el("button", { type: "button", "aria-label": tr("zurück"), title: tr("zurück"), text: "‹", onclick: () => choose({ day: stepped(-1) }) }),
          el("button", { type: "button", text: tr("Heute"), onclick: () => choose({ day: today() }) }),
          el("button", { type: "button", "aria-label": tr("weiter"), title: tr("weiter"), text: "›", onclick: () => choose({ day: stepped(1) }) }),
        ]),
    el("h2", { text: heading(days) }),
    loading ? el("span", { class: "quiet", text: tr("lädt …") }) : null,
    hands
      ? el("button", {
          type: "button",
          class: choice.strip ? "current" : null,
          "aria-pressed": String(choice.strip),
          title: tr("Aufgaben neben dem Kalender, zum Ziehen in den Tag"),
          text: tr("Aufgaben"),
          onclick: () => choose({ strip: !choice.strip }),
        })
      : null,
    choice.mode === "day" || choice.mode === "week"
      ? el("button", {
          type: "button",
          class: drawing ? "current" : null,
          "aria-pressed": String(drawing),
          title: tr("Einen Zeitblock anlegen: danach in den Tag klicken"),
          text: tr("+ Block"),
          onclick: () => {
            drawing = !drawing;
            update({});
          },
        })
      : null,
    el("button", {
      type: "button",
      class: choice.due ? "current" : null,
      "aria-pressed": String(choice.due),
      title: tr("Fällige Aufgaben zeigen, und Aufgaben eines ganzen Tages im Band"),
      text: tr("Fällige"),
      onclick: () => choose({ due: !choice.due }),
    }),
    el(
      "div",
      { class: "modes", role: "group", "aria-label": tr("Ansicht") },
      [
        ["day", tr("Ansicht|Tag")],
        ["week", tr("Ansicht|Woche")],
        ["month", tr("Ansicht|Monat")],
        ["list", tr("Liste")],
      ].map(([mode, title]) =>
        el("button", { type: "button", class: choice.mode === mode ? "current" : null, "aria-pressed": String(choice.mode === mode), text: title, onclick: () => choose({ mode }) }),
      ),
    ),
  ]);
}

// Where the hours were scrolled to, kept across drawing; 7:00 at first.
let scrolled = 7 * HOUR;

// Draws the calendar into `node`, with the strip beside it when it is
// switched on. The strip scrolls on its own, so where it stood is put
// back, and its search keeps focus and caret.
export function drawCalendar(node, ctx) {
  hands = ctx;
  const before = node.querySelector(":scope > .cal-frame");
  const top = before?.querySelector(".strip-scroll")?.scrollTop ?? 0;
  const restore = keepStrip(before);
  ghost = null;
  const cal = calendarView();
  let frame = null;
  if (choice.strip) {
    const folded = stripFolded(...STRIP);
    frame = el("div", { class: `cal-frame with-strip${folded ? " strip-folded" : ""}`, style: `--strip: ${widthOf(...STRIP)}px` }, [
      side(),
      folded ? null : resizer(...STRIP, () => frame),
      cal,
    ]);
  } else {
    stripIds = [];
    frame = el("div", { class: "cal-frame" }, cal);
  }
  replace(node, frame);
  const box = node.querySelector(".strip-scroll");
  if (box && top) box.scrollTop = top;
  restore(node);
}

function calendarView() {
  const days = shownDays();
  const { data, error } = occurrences(days[0], days[days.length - 1]);
  // A calendar switched off in the pane is not drawn (ADR 0159 §2).
  const list = (data ?? []).filter((a) => calendarShown(a.calendar));
  // The calendar shows times, not now: what a closed timebox hides is
  // here too (ADR 0157 §4).
  const statuses = [...state.statuses, ...state.hidden];
  if (choice.mode === "month" || choice.mode === "list") {
    const lines = linesByDay(list, statuses, days, choice.due);
    return el("div", { class: `cal cal-${choice.mode}` }, [
      toolbar(days, !data && !error),
      error ? el("p", { class: "empty", text: `${tr("Termine nicht geladen:")} ${error}` }) : null,
      choice.mode === "month" ? monthView(days, lines) : listView(days, lines, !data && !error),
    ]);
  }
  const blocks = [...timedAppointments(list), ...taskBlocks(statuses, choice.due)];
  const bars = bandBars(list, days);
  const tasks = choice.due ? taskBars(statuses, days) : [];
  // The account's days may differ from this browser's by one.
  const boxes = boxOccurrences(addDays(days[0], -1), addDays(days[days.length - 1], 1));
  const bands = timeboxBlocks(boxes.data ?? [], state.timeboxes);
  drawnBands = bands;
  const columns = `--days: ${days.length}`;

  const head = el(
    "div",
    { class: "cal-head", style: columns },
    [
      el("span", { class: "gutter" }),
      ...days.map((day) =>
        el("button", {
          type: "button",
          class: `dayhead${day === today() ? " today" : ""}`,
          title: choice.mode === "week" ? tr("Diesen Tag zeigen") : null,
          text: shortDay({ date: day }),
          onclick: () => choose({ mode: "day", day }),
        }),
      ),
    ],
  );

  const band = el("div", { class: "cal-band", style: columns }, [
    el("span", { class: "gutter", text: tr("ganztägig") }),
    el(
      "div",
      { class: `bars${canMake() ? " makes" : ""}`, title: canMake() ? tr("Klick: ganztägiger Termin") : null, onclick: (event) => makeAllDay(event, days), ...dayDrop((event) => days[bandIndex(event, days)], (event) => bandMark(event, days)) },
      bars.map((bar) => {
        const a = bar.occurrence;
        const moves = canMove(a);
        const node = el(
          moves ? "div" : "button",
          {
            // Taken by a later day of the bar, it keeps that many days to it.
            ...(moves ? { ...pressed, ...appointmentDrag(a, (event) => ({ days: dayNumber(days[bandIndex({ currentTarget: event.currentTarget.parentNode, clientX: event.clientX }, days)]) - dayNumber(a.start.date) })) } : { type: "button" }),
            class: `bar${a.status === "tentative" ? " tentative" : ""}${bar.cutBefore ? " cut-before" : ""}${bar.cutAfter ? " cut-after" : ""}${state.appointment === a ? " selected" : ""}`,
            title: [a.title, a.location].filter(Boolean).join(" · "),
            text: a.title,
            onclick: () => chooseAppointment(a),
          },
        );
        node.style.gridColumn = `${bar.from + 1} / ${bar.to + 2}`;
        return tinted(node, a.calendar);
      }).concat(
        tasks.map((bar) => {
          const task = bar.status.task;
          const moves = movable(bar);
          const node = el(moves ? "div" : "button", {
            ...(moves ? { ...pressed, ...dragOf(task.id, "grid") } : { type: "button" }),
            class: `bar task${dueClass(bar)}${isOpen(task) ? "" : " done"}${state.selected === task.id ? " selected" : ""}`,
            title: task.title,
            text: [bar.deadline ? null : "☐", task.title, bar.due ? `· ${tr("fällig")}` : null].filter(Boolean).join(" "),
            onclick: () => update({ selected: task.id, appointment: null, pane: "detail" }),
          });
          node.style.gridColumn = `${bar.at + 1}`;
          return node;
        }),
      ),
    ),
  ]);

  // ADR 0158 §3: the scale in the sun's three tones, after the first
  // day shown; nothing without a location.
  const sun = timeline(sunDays(addDays(days[0], -1), addDays(days[days.length - 1], 1)));
  const sunlit = gradient(phases(sun, days[0]));
  const hours = el(
    "div",
    { class: sunlit ? "hours sunlit" : "hours", "aria-hidden": "true", style: sunlit ? `background: ${sunlit}` : null },
    Array.from({ length: 24 }, (_, h) => el("span", { text: h ? `${pad(h)}:00` : "" })),
  );
  const body = el(
    "div",
    { class: "cal-body", onscroll: (event) => (scrolled = event.target.scrollTop) },
    el("div", { class: "cal-grid", style: `${columns}; --hour: ${HOUR}px` }, [hours, ...days.map((day) => column(day, blocks, bands, sun))]),
  );
  // Drawn into the page by the caller; then the hours go back where they were.
  queueMicrotask(() => {
    body.scrollTop = scrolled;
  });

  return el("div", { class: `cal cal-${choice.mode}` }, [
    toolbar(days, !data && !error),
    error ? el("p", { class: "empty", text: `${tr("Termine nicht geladen:")} ${error}` }) : null,
    head,
    bars.length || tasks.length || canMake() || choice.strip ? band : null,
    body,
    blockDialog(),
  ]);
}
