// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// A folder in the view Review (web/lib/review.js, ADR 0156 §6) on
// synthetic places: its active and held projects, subfolders included,
// with their next action. Run by `make check` with node, no packages.

const root = new URL("../../", import.meta.url);
const { folderProjects } = await import(new URL("web/lib/review.js", root));

let failed = 0;
let checks = 0;
const same = (what, got, want) => {
  checks += 1;
  const [g, w] = [JSON.stringify(got), JSON.stringify(want)];
  if (g !== w) {
    failed += 1;
    console.error(`not ok  ${what}: ${g}, want ${w}`);
  }
};

const folders = [
  { id: "f1", title: "Home", status: "active" },
  { id: "f2", title: "Garden", parent: "f1", status: "active" },
  { id: "f3", title: "Work", status: "active" },
];
const projects = [
  { id: "p1", title: "Shed", folder: "f2", position: 1, status: "on_hold" },
  { id: "p2", title: "Hedge", folder: "f2", position: 0, status: "active" },
  { id: "p3", title: "Roof", folder: "f1", position: 2, status: "completed" },
  { id: "p4", title: "Kitchen", folder: "f1", position: 3, status: "dropped" },
  { id: "p5", title: "Taxes", folder: "f3", position: 0, status: "active" },
];
const task = (id, project, position, more = {}) => ({ task: { id, project, position, ...more.task }, available: more.available ?? true });
const statuses = [
  task("t1", "p2", 2),
  task("t2", "p2", 1),
  task("t3", "p2", 0, { available: false }),
  task("t4", "p2", -1, { task: { completed_at: "2026-12-01T08:00:00Z" } }),
  task("t5", "p1", 0, { available: false }),
];
const shown = (folder) =>
  folderProjects(folder, { folders, projects, statuses }).map((r) => [r.project.id, r.held, r.next?.id ?? null]);

same("a folder holds the projects of its subfolders, open only, by position", shown("f1"), [
  ["p2", false, "t2"],
  ["p1", true, null],
]);
same("a subfolder only its own", shown("f2"), [
  ["p2", false, "t2"],
  ["p1", true, null],
]);
same("another folder", shown("f3"), [["p5", false, null]]);

console.log(`review: ${checks} checks${failed ? `, ${failed} failed` : " ok"}`);
if (failed) process.exit(1);
