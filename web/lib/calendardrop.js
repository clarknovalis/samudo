// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// What dragging in the calendar writes (ADR 0152 §3, §4): a task dropped
// into the hour grid, the band of whole days or back onto the strip, a
// line of the month taken to another day, and a block stretched at its
// lower edge. Nothing here touches the page;
// calendar.js turns a pointer into a day and a minute and sends what
// these functions return.

import { isBlocks } from "./blocks.js";
import { atInstant, onDay } from "./zoned.js";

// The grid of a drop, in minutes.
export const STEP = 15;
// What a task planned at a time lasts without planned_duration or an
// estimate (ADR 0047 §11).
export const TASK_MINUTES = 30;
const DAY = 24 * 60;

// `PT1H30M` as minutes, null for none.
function minutesOf(period) {
  const m = /^PT(?:(\d+)H)?(?:(\d+)M)?$/.exec(period ?? "");
  if (!m || (!m[1] && !m[2])) return null;
  return Number(m[1] ?? 0) * 60 + Number(m[2] ?? 0);
}

// Minutes as a period of the wire.
export function period(minutes) {
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  return `PT${h ? `${h}H` : ""}${m || !h ? `${m}M` : ""}`;
}

// The minute of the day at `y` pixels down a column of `hour` pixels an
// hour.
export const minuteAt = (y, hour) => (y / hour) * 60;

// The start of the step a minute lies in, kept inside the day.
export function snap(minute, step = STEP) {
  const at = Math.floor(minute / step) * step;
  return Math.max(0, Math.min(DAY - step, at));
}

// How long a task's block is: its planned duration, else its estimate,
// else the default.
export function lengthOf(task) {
  return minutesOf(task.planned_duration) ?? minutesOf(task.estimate) ?? TASK_MINUTES;
}

const set = (task, value) => ({ id: task.id, field: "planned", value });

// Tasks dropped at `minute` of `day` (a local day and time of this
// browser, as the grid draws them): one after the other in the order
// given, each with its length and each on the grid. The instant is written in `zone`, the
// account's; one this browser does not know leaves it in the browser's.
export function dropAt(tasks, day, minute, zone) {
  const hh = String(Math.floor(minute / 60)).padStart(2, "0");
  const mm = String(minute % 60).padStart(2, "0");
  const first = new Date(`${day}T${hh}:${mm}:00`).getTime();
  if (Number.isNaN(first)) return [];
  const own = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const starts = startsOf(tasks);
  const changes = [];
  for (const [i, task] of tasks.entries()) {
    const ms = first + starts[i] * 60000;
    const at = (zone ? atInstant(ms, zone) : null) ?? atInstant(ms, own);
    if (!at) return [];
    changes.push(set(task, { at }));
  }
  return changes;
}

// Where each of several tasks dropped together starts, in minutes after
// the first: after the one before it, on the next step of the grid, so a
// task of five minutes does not put the next one at 13:05.
function startsOf(tasks) {
  const starts = [];
  let at = 0;
  for (const task of tasks) {
    starts.push(at);
    at = Math.ceil((at + lengthOf(task)) / STEP) * STEP;
  }
  return starts;
}

// How long a drop of these tasks is from its first start to its last end,
// for the block that shows where it would land.
export function spanOf(tasks) {
  if (!tasks.length) return 0;
  return startsOf(tasks)[tasks.length - 1] + lengthOf(tasks[tasks.length - 1]);
}

// Tasks dropped on a whole day: the band, or a day of the month. One
// that is planned for that day already is left alone.
export const dropOnDay = (tasks, day) => tasks.filter((task) => task.planned?.date !== day).map((task) => set(task, { date: day }));

const pad = (n) => String(n).padStart(2, "0");
const dayOfDate = (d) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
const DAY_MS = 24 * 60 * 60000;
const dayNumber = (day) => Date.UTC(Number(day.slice(0, 4)), Number(day.slice(5, 7)) - 1, Number(day.slice(8, 10))) / DAY_MS;

// Tasks dropped on a day of the month (ADR 0152 §3, §4): a time of day
// is kept, with its zone and the offset the zone has on the new day; a
// task without one is planned for the whole day. The month draws a task
// on its day in this browser's zone, so a time moves by as many days as
// lie between that day and `day`, which is the same day in the task's
// zone unless the two zones are apart over midnight. What would not
// change is left alone.
export function moveToDay(tasks, day) {
  const changes = [];
  for (const task of tasks) {
    const at = task.planned?.at;
    const shown = at ? new Date(at.replace(/\[[^\]]*\]$/, "")) : null;
    if (!shown || Number.isNaN(shown.getTime())) {
      if (task.planned?.date !== day) changes.push(set(task, { date: day }));
      continue;
    }
    const days = dayNumber(day) - dayNumber(dayOfDate(shown));
    if (!days) continue;
    const there = new Date((dayNumber(at.slice(0, 10)) + days) * DAY_MS).toISOString().slice(0, 10);
    changes.push(set(task, onDay(task.planned, there)));
  }
  return changes;
}

// Tasks dropped back onto the strip: no longer planned.
export const dropBack = (tasks) => tasks.filter((task) => task.planned).map((task) => set(task, null));

// A block stretched to `minutes`: the nearest step, at least one, into the
// field its length comes from, so the block follows the pointer. Null
// when nothing changes.
export function resized(task, minutes) {
  const length = Math.max(STEP, Math.round(minutes / STEP) * STEP);
  const field = minutesOf(task.planned_duration) !== null ? "planned_duration" : "estimate";
  if (minutesOf(task[field]) === length) return null;
  return { id: task.id, field, value: period(length) };
}

// What the strip shows of its source: open and available, and not in the
// grid already. A task planned for a whole day has no time yet and stays.
export function stripShows(status) {
  const task = status.task;
  return !task.completed_at && !task.dropped_at && Boolean(status.available) && !task.planned?.at;
}

// The sources the strip offers, as views: Today and the inbox, then the
// plain perspectives in their order, then the timeboxes (ADR 0157 §3).
// Block perspectives are not among them (§2).
const byPosition = (a, b) => a.position - b.position || a.title.localeCompare(b.title);
export function sources(perspectives, timeboxes = []) {
  const plain = perspectives
    .filter((p) => !isBlocks(p))
    .sort(byPosition)
    .map((p) => ({ kind: "perspective", perspective: p.id }));
  // Templates, then the blocks not over yet, by start (ADR 0157 §9).
  const now = Date.now();
  const templates = timeboxes.filter((t) => !t.start && !t.end && !t.replaces).sort(byPosition);
  const blocks = timeboxes.filter((t) => t.start && t.end && Date.parse(t.end) > now).sort((a, b) => Date.parse(a.start) - Date.parse(b.start));
  const boxes = [...templates, ...blocks].map((t) => ({ kind: "timebox", timebox: t.id }));
  return [{ kind: "today" }, { kind: "inbox" }, ...plain, ...boxes];
}

export const sourceKey = (view) => (view.kind === "perspective" ? view.perspective : view.kind === "timebox" ? `timebox:${view.timebox}` : view.kind);

// The source a browser kept, or Today when it is gone.
export function sourceOf(kept, perspectives, timeboxes = []) {
  const all = sources(perspectives, timeboxes);
  return all.find((view) => sourceKey(view) === kept) ?? all[0];
}

// The occurrences of the timeboxes (`GET /timeboxes/occurrences`) as
// blocks of the grid, behind everything else (ADR 0157 §3): the box, and
// start and end as Dates. One whose box is gone is left out.
export function timeboxBlocks(occurrences, timeboxes) {
  return occurrences.flatMap((o) => {
    const timebox = timeboxes.find((t) => t.id === o.timebox);
    return timebox ? [{ kind: "timebox", timebox, start: new Date(o.start), end: new Date(o.end) }] : [];
  });
}

// --- Appointments (ADR 0068 §11, ADR 0152 §4) ---------------------------------
//
// An appointment's block, bar or line moved or stretched: what its start
// and end become, as the edit route takes them. Each answers
// { start, end } (end only when the appointment has one), or null when
// nothing would change.

const ZONE = /\[([^\]]+)\]$/;
const msOf = (when) => new Date(when.at.replace(ZONE, "")).getTime();
const zoneOf = (when) => ZONE.exec(when?.at ?? "")?.[1] ?? null;
const ownZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;
const dayAfter = (day, days) => new Date((dayNumber(day) + days) * DAY_MS).toISOString().slice(0, 10);
// The day a time of the wire is written on, in its own zone.
const dateOf = (when) => when.date ?? when.at.slice(0, 10);
// The wall time of a time of the wire, in its own zone, as milliseconds
// counted as if it were UTC: what a shift on the clock is measured in.
const wallOf = (when) => Date.parse(`${when.at.slice(0, 19)}Z`);

// How many days an appointment of whole days covers, at least one.
function daysLong(o) {
  if (!o.end?.date) return 1;
  return Math.max(1, dayNumber(o.end.date) - dayNumber(o.start.date));
}

// The local days a time lies on in this browser, as the grid draws it.
const shownDay = (when) => dayOfDate(new Date(msOf(when)));

// A time from `ms` in the zone the appointment is written in, else the
// account's, else this browser's.
function zonedFrom(ms, o, zone) {
  for (const z of [zoneOf(o.start), zone, ownZone()]) {
    if (!z) continue;
    const at = atInstant(ms, z);
    if (at) return { at };
  }
  return null;
}

// An appointment dropped at `minute` of `day` of the grid (a local day and
// time of this browser): its length stays; one of whole days becomes one
// of an hour, like a new one (ADR 0068 §11).
export function appointmentAt(o, day, minute, zone) {
  const first = new Date(`${day}T${pad(Math.floor(minute / 60))}:${pad(minute % 60)}:00`).getTime();
  if (Number.isNaN(first)) return null;
  const start = zonedFrom(first, o, zone);
  if (!start) return null;
  if (o.start.at && msOf(o.start) === first) return null;
  const length = o.start.date ? 60 * 60000 : o.end?.at ? msOf(o.end) - msOf(o.start) : null;
  if (length === null) return { start };
  const end = zonedFrom(first + length, o, zone);
  return end ? { start, end } : null;
}

// An appointment dropped on a day of the band: whole days from `day` on,
// as many as it covered (one with a time: the days it lies on).
export function appointmentOnDay(o, day) {
  let days;
  if (o.start.date) {
    if (o.start.date === day) return null;
    days = daysLong(o);
  } else {
    const first = shownDay(o.start);
    const last = o.end?.at && msOf(o.end) > msOf(o.start) ? dayOfDate(new Date(msOf(o.end) - 1)) : first;
    days = dayNumber(last) - dayNumber(first) + 1;
  }
  return { start: { date: day }, end: { date: dayAfter(day, days) } };
}

// An appointment taken to another day of the month: whole days move as
// a whole, a time keeps its time of day in its zone, with the offset the
// zone has there, and its length. The month draws it on its day in this
// browser's zone; the move is the number of days between that and `day`.
export function appointmentToDay(o, day) {
  if (o.start.date) {
    const days = dayNumber(day) - dayNumber(o.start.date);
    if (!days) return null;
    return { start: { date: day }, ...(o.end?.date ? { end: { date: dayAfter(o.end.date, days) } } : {}) };
  }
  const days = dayNumber(day) - dayNumber(shownDay(o.start));
  if (!days) return null;
  const start = onDay(o.start, dayAfter(dateOf(o.start), days));
  if (!start?.at) return null;
  if (!o.end?.at) return { start };
  const end = zonedFrom(msOf(start) + msOf(o.end) - msOf(o.start), o, null);
  return end ? { start, end } : null;
}

// An appointment's block stretched at its lower edge to `minutes`: the
// nearest step, at least one, as for a task.
export function appointmentStretched(o, minutes) {
  if (!o.start.at) return null;
  const length = Math.max(STEP, Math.round(minutes / STEP) * STEP);
  if (o.end?.at && msOf(o.end) - msOf(o.start) === length * 60000) return null;
  const end = zonedFrom(msOf(o.start) + length * 60000, o, null);
  return end ? { start: o.start, end } : null;
}

// What `times`, the new start and end of the occurrence `o`, are for the
// whole series `main` (range "all", ADR 0068 §4): samu-core sets the
// series' start to the patch's, so the occurrence's move is laid onto
// the series' own start, by the same days and the same time on the
// clock; the length is the occurrence's new one. Without that an edit of
// the fifth occurrence made it the first.
export function seriesTimes(main, o, times) {
  const shift = dayNumber(dateOf(times.start)) - dayNumber(dateOf(o.start));
  const mainDay = dayAfter(dateOf(main.start), shift);
  let start;
  if (times.start.date) start = { date: mainDay };
  else if (o.start.at && main.start.at) {
    const wall = new Date(wallOf(main.start) + wallOf(times.start) - wallOf(o.start));
    const day = wall.toISOString().slice(0, 10);
    const zone = zoneOf(main.start) ?? zoneOf(times.start) ?? ownZone();
    start = onDay({ at: `${day}T${pad(wall.getUTCHours())}:${pad(wall.getUTCMinutes())}:00Z[${zone}]` }, day);
  } else start = onDay(times.start, mainDay);
  if (!start) return times;
  if (!times.end) return { start };
  if (start.date) return { start, end: { date: dayAfter(start.date, dayNumber(times.end.date) - dayNumber(times.start.date)) } };
  if (!start.at || !times.end.at) return { start };
  const end = zonedFrom(msOf(start) + msOf(times.end) - msOf(times.start), { start }, null);
  return end ? { start, end } : { start };
}
