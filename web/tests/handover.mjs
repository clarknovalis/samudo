// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// What the message line says after a hand-over as a note (ADR 0153 §8):
// web/lib/handovertext.js. Run by `make check` with node, no packages.

import assert from "node:assert/strict";

const root = new URL("../../", import.meta.url);
const { handedOver } = await import(new URL("web/lib/handovertext.js", root));
const { forceLang } = await import(new URL("web/lib/i18n.js", root));

forceLang("de");
assert.equal(handedOver({ tasks: 1, files: 0, bytes: 0 }), "Als Notiz übergeben: 1 Aufgabe, 0 Dateien.");
assert.equal(
  handedOver({ tasks: 3, files: 1, bytes: 9, link: "01936f5e-8a00-7c3e-9b1a-0000000000bb" }),
  "Als Notiz übergeben: 3 Aufgaben, 1 Datei. Der Verweis hängt jetzt daran.",
);

forceLang("en");
assert.equal(handedOver({ tasks: 2, files: 2, bytes: 9 }), "Handed over as a note: 2 tasks, 2 files.");
assert.equal(
  handedOver({ tasks: 1, files: 1, bytes: 9, link: "x" }),
  "Handed over as a note: 1 task, 1 file. The reference now hangs on it.",
);

console.log("handover: ok");
