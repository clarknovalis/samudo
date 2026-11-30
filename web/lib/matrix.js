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
