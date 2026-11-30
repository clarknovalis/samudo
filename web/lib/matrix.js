// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The Eisenhower matrix (ADR 0149 §2–4): the quadrant of a task, computed
// from its priority, its due state, its tags and its flag, never stored.
// The same rule as samu_core::matrix; web/tests/matrix.mjs holds it to the
// cases samu-core meets as well (testdata/matrix/cases.json). Pure: no
// DOM, no state of the page.

// In the order they are shown and grouped: the four quadrants, then what
// is not sorted. The names are those of samu-core and the CLI.
export const QUADRANTS = ["do", "schedule", "delegate", "drop", "unsorted"];

// `root` and every tag below it, stopping at a cycle.
export function tagTree(root, tags) {
  const found = new Set([root]);
  for (;;) {
    const before = found.size;
    for (const tag of tags) {
      if (tag.parent && found.has(tag.parent)) found.add(tag.id);
    }
    if (found.size === before) return found;
  }
}

// The rule of a view (§9): the account's settings, each replaced by the
// perspective's own (`own`, its `matrix`) where it has one. `tags` are all
// tags, for those below the urgent one.
export function ruleOf(settings, own, tags) {
  const important = own?.important ?? settings?.matrix_important;
  const urgentTag = own?.urgent_tag ?? settings?.matrix_urgent_tag ?? null;
  return {
    // Only A and B are thresholds; anything else is the default.
    important: important === "A" ? "A" : "B",
    urgentTag,
    urgentTags: urgentTag ? tagTree(urgentTag, tags ?? []) : new Set(),
    flag: Boolean(own?.flag ?? settings?.matrix_flag),
  };
}

// Whether the task of a status is urgent (§3): overdue or due soon as the
// server computed it, flagged where the flag counts, or under the urgent
// tag.
export function urgent(rule, status) {
  const task = status.task;
  return (
    status.due === "soon" ||
    status.due === "overdue" ||
    (rule.flag && Boolean(task.flagged)) ||
    (task.tags ?? []).some((t) => rule.urgentTags.has(t.tag))
  );
}

// The quadrant of the task of a status; null for a completed or dropped
// one, which is not in the matrix (§4).
export function quadrantOf(rule, status) {
  const task = status.task;
  if (task.completed_at || task.dropped_at) return null;
  // A priority from a newer samu sorts nothing here.
  if (!["A", "B", "C"].includes(task.priority)) return "unsorted";
  const important = task.priority <= rule.important;
  const isUrgent = urgent(rule, status);
  return important ? (isUrgent ? "do" : "schedule") : isUrgent ? "delegate" : "drop";
}

// --- The display (§5, §6) ------------------------------------------------

// The statuses of a view by quadrant; a closed task is in none (§4).
export function placed(rule, statuses) {
  const out = Object.fromEntries(QUADRANTS.map((q) => [q, []]));
  for (const status of statuses) {
    const quadrant = quadrantOf(rule, status);
    if (quadrant) out[quadrant].push(status);
  }
  return out;
}

// The tag that makes a task urgent: the urgent tag or the first one below
// it the task carries; null when it has none.
export function urgentTagOf(rule, task) {
  return (task.tags ?? []).find((t) => rule.urgentTags.has(t.tag))?.tag ?? null;
}

// The columns a quadrant sorts by (§5).
export const SORTABLE = ["priority", "due", "flag", "tag"];

const RANK = { A: 1, B: 2, C: 3 };
const dueOf = (status) => status.task.due?.date ?? status.task.due?.at ?? null;

// One key of the order; what lacks the value goes last either way.
function by(value, desc = false) {
  const sign = desc ? -1 : 1;
  return (a, b) => {
    const va = value(a);
    const vb = value(b);
    if (va === vb) return 0;
    if (va === null) return 1;
    if (vb === null) return -1;
    return sign * (typeof va === "number" ? va - vb : String(va).localeCompare(String(vb), "de"));
  };
}

// The order of a quadrant (§5). `sort` is `{ by, desc }` of a clicked
// column head or null; without one, a task in a state that is not the
// first of its workflow comes first (`working(status)`), then priority,
// due date and title. `tagName(id)` names a tag for the column of the
// urgent tag.
export function quadrantOrder(rule, sort, { working = () => false, tagName = (id) => id } = {}) {
  const values = {
    priority: (s) => RANK[s.task.priority] ?? null,
    due: dueOf,
    flag: (s) => (s.task.flagged ? 0 : null),
    tag: (s) => {
      const tag = urgentTagOf(rule, s.task);
      return tag ? tagName(tag) : null;
    },
  };
  const rest = [by((s) => (working(s) ? 0 : 1)), by(values.priority), by(values.due), by((s) => s.task.title)];
  const keys = sort && values[sort.by] ? [by(values[sort.by], Boolean(sort.desc)), ...rest] : rest;
  return (a, b) => {
    for (const key of keys) {
      const c = key(a, b);
      if (c) return c;
    }
    return 0;
  };
}

// The order of the strip "not sorted" (§6): what is urgent first, then
// the newest.
export function stripOrder(rule) {
  const keys = [by((s) => (urgent(rule, s) ? 0 : 1)), by((s) => s.task.created ?? null, true), by((s) => s.task.title)];
  return (a, b) => keys[0](a, b) || keys[1](a, b) || keys[2](a, b);
}

// What a click on a column head makes of a quadrant's sorting: upward,
// downward, then none again.
export function nextSort(sort, column) {
  if (sort?.by !== column) return { by: column, desc: false };
  return sort.desc ? null : { by: column, desc: true };
}

// --- Sorting a task into a quadrant (§7, §8) ------------------------------

const FOUR = ["do", "schedule", "delegate", "drop"];
const UPPER = ["do", "schedule"];
const URGENT = ["do", "delegate"];

const isImportant = (rule, task) => ["A", "B", "C"].includes(task.priority) && task.priority <= rule.important;

// The drop zones in the head of a quadrant (§8), only what makes sense
// there: the priorities of its row, then the means of its column. `due`
// and `later` ask for a date; `tag` and `untag` need an urgent tag.
export function zonesOf(rule, quadrant) {
  if (!FOUR.includes(quadrant)) return [];
  const strict = rule.important === "A";
  const row = UPPER.includes(quadrant) ? (strict ? ["A"] : ["A", "B"]) : strict ? ["B", "C"] : ["C"];
  const column = URGENT.includes(quadrant) ? ["due", rule.urgentTag ? "tag" : null] : ["later", rule.urgentTag ? "untag" : null];
  return [...row, ...column.filter(Boolean)];
}

// What a drop of the task of `status` on `target` writes (§7): a quadrant
// or "unsorted", with `zone` one of zonesOf(rule, target) or null for the
// plain drop. Answers `{ ops, ask }`. `ops` are the writes, each
// `{ set, value }`, `{ addTag }` or `{ removeTag }`. `ask` says that a
// date is wanted before anything is written: "due" for one that makes the
// task urgent, "later" for one that lets it be urgent no longer; the date
// then goes to the field `due`.
export function sortInto(rule, status, target, zone = null) {
  const task = status.task;
  const ops = [];
  if (target === "unsorted") {
    // On the strip only the priority goes.
    if (task.priority) ops.push({ set: "priority", value: null });
    return { ops, ask: null };
  }
  if (!FOUR.includes(target)) return { ops, ask: null };

  // The row: the priority, without a dialog.
  let priority = task.priority ?? null;
  if (["A", "B", "C"].includes(zone)) priority = zone;
  else if (!UPPER.includes(target)) priority = "C";
  else if (!isImportant(rule, task)) priority = "A";
  if (priority !== (task.priority ?? null)) ops.push({ set: "priority", value: priority });

  // The column: what makes it urgent, or what made it.
  const carried = (task.tags ?? []).map((t) => t.tag).filter((t) => rule.urgentTags.has(t));
  let ask = null;
  if (URGENT.includes(target)) {
    const named = rule.urgentTag && !carried.includes(rule.urgentTag) ? [{ addTag: rule.urgentTag }] : [];
    if (zone === "due") ask = "due";
    else if (zone === "tag") ops.push(...named);
    else if (!urgent(rule, status)) {
      if (rule.urgentTag) ops.push(...named);
      else if (rule.flag) ops.push({ set: "flagged", value: true });
      else ask = "due";
    }
  } else {
    for (const tag of carried) ops.push({ removeTag: tag });
    if (zone !== "untag") {
      if (rule.flag && task.flagged) ops.push({ set: "flagged", value: false });
      // Urgent by its date, it would jump back.
      if (zone === "later" || status.due === "soon" || status.due === "overdue") ask = "later";
    }
  }
  return { ops, ask };
}

const pad = (n) => String(n).padStart(2, "0");
const dayText = (date) => `${date.getUTCFullYear()}-${pad(date.getUTCMonth() + 1)}-${pad(date.getUTCDate())}`;
const dayDate = (day) => new Date(`${day}T00:00:00Z`);

function plusDays(day, days) {
  const date = dayDate(day);
  date.setUTCDate(date.getUTCDate() + days);
  return dayText(date);
}

// The days the small choice offers (§7) on `today` ("2026-03-10"), as
// `[name, day]`: for "due" today, tomorrow and the Sunday of this week;
// for "later" the Monday of next week and the same day a month on (the
// last of that month where it has no such day).
export function dayChoices(ask, today) {
  const weekday = dayDate(today).getUTCDay();
  if (ask === "due") {
    return [
      ["today", today],
      ["tomorrow", plusDays(today, 1)],
      ["week", plusDays(today, (7 - weekday) % 7)],
    ];
  }
  const month = dayDate(today);
  const day = month.getUTCDate();
  month.setUTCDate(1);
  month.setUTCMonth(month.getUTCMonth() + 1);
  const last = new Date(Date.UTC(month.getUTCFullYear(), month.getUTCMonth() + 1, 0)).getUTCDate();
  month.setUTCDate(Math.min(day, last));
  return [
    ["next-week", plusDays(today, ((8 - weekday) % 7) || 7)],
    ["month", dayText(month)],
  ];
}
