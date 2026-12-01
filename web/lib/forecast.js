// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The order of a day of Forecast (ADR 0047 §10), as samu-core's
// `day_order` has it: the appointments over whole days, then appointments
// and tasks with a time by that time, the appointment first where both
// start together, then the tasks without one. Nothing here touches the
// page.

// The instant of a zoned time of the wire, in milliseconds.
const instant = (at) => new Date(at.replace(/\[[^\]]*\]$/, "")).getTime();

// The lines of a section, each `{ appointment }` or `{ row }`. Both lists
// come in the order the server gives them, which stays within one time.
export function dayOrder(appointments = [], rows = []) {
  const key = (line) => {
    if (line.appointment) {
      const start = line.appointment.start ?? {};
      return start.date ? [0, 0, 0] : start.at ? [1, instant(start.at), 0] : [2, 0, 0];
    }
    return line.row.at ? [1, instant(line.row.at), 1] : [3, 0, 1];
  };
  return [...appointments.map((appointment) => ({ appointment })), ...rows.map((row) => ({ row }))]
    .map((line, index) => ({ line, key: [...key(line), index] }))
    .sort((a, b) => {
      const at = a.key.findIndex((k, i) => k !== b.key[i]);
      return at < 0 ? 0 : a.key[at] - b.key[at];
    })
    .map(({ line }) => line);
}

// The lines in runs of one kind, so that appointments and tasks each stay
// in a list of their own: `[{ appointments: [...] }, { rows: [...] }, …]`.
export function runs(lines) {
  const out = [];
  for (const line of lines) {
    const kind = line.appointment ? "appointments" : "rows";
    const last = out[out.length - 1];
    if (last?.[kind]) last[kind].push(line[kind === "rows" ? "row" : "appointment"]);
    else out.push({ [kind]: [line[kind === "rows" ? "row" : "appointment"]] });
  }
  return out;
}

// The appointments of `day` out of Forecast's sections, in the order of
// that day: what Today shows above its tasks.
export const appointmentsOn = (sections, day) =>
  sections.find((s) => s.section === "day" && s.date === day)?.appointments ?? [];

// Which of a row's times placed it: "planned", "due", or null without
// `at`. A task planned and due on one day stands at the planned time.
export function placedBy(row) {
  if (!row.at) return null;
  const planned = row.status.task.planned?.at;
  return planned && instant(planned) === instant(row.at) ? "planned" : "due";
}
