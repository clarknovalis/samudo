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
