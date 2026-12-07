// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The focus's helpers (web/lib/jump.js, ADR 0155) on synthetic places:
// what the palette offers, which object a focus is, and the greyed path
// above it. Run by `make check` with node, no packages.

const root = new URL("../../", import.meta.url);
const { focusOf, focusPath, focusTargets } = await import(new URL("web/lib/jump.js", root));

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
  { id: "f1", title: "Work", position: 0, status: "active" },
  { id: "f2", title: "Garden", parent: "f1", position: 0, status: "active" },
  { id: "f3", title: "Old", position: 1, status: "dropped" },
];
const projects = [
  { id: "p1", title: "Hedge", folder: "f2", position: 0, status: "active" },
  { id: "p2", title: "Shed", folder: "f2", position: 1, status: "on_hold" },
  { id: "p3", title: "Done", position: 2, status: "completed" },
];
const tags = [
  { id: "t1", title: "home", position: 0, status: "active" },
  { id: "t2", title: "phone", parent: "t1", position: 0, status: "on_hold" },
  { id: "t3", title: "gone", position: 1, status: "dropped" },
];
const places = { folders, projects, tags };

same("what the palette offers", focusTargets(places).map((t) => `${t.kind}:${t.title}`), [
  "folder:Work",
  "folder:Work/Garden",
  "project:Work/Garden/Hedge",
  "project:Work/Garden/Shed",
  "tag:@home",
  "tag:@home/phone",
]);
same("a target carries its id", focusTargets(places)[2].id, "p1");
same("a folder", focusOf("f2", places)?.kind, "folder");
same("a project", focusOf("p1", places)?.object.title, "Hedge");
same("a tag", focusOf("t2", places)?.kind, "tag");
same("none", focusOf(null, places), null);
same("gone", focusOf("x", places), null);
same("the path above a project", [...focusPath("p1", places)], ["f2", "f1"]);
same("the path above a folder", [...focusPath("f2", places)], ["f1"]);
same("nothing above a top folder", [...focusPath("f1", places)], []);
same("nothing above a tag", [...focusPath("t1", places)], []);

if (checks < 10) {
  console.error("focus: too few checks");
  process.exit(1);
}
if (failed) process.exit(1);
console.log(`focus: ${checks} checks ok`);
