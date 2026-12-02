// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The words of a hand-over as a note (ADR 0153). No DOM and no state
// here, so node can test it.

import { tr } from "./i18n.js";

// What the message line says after a hand-over. No DOM, so node can
// test it.
export function handedOver(answer) {
  const parts = [
    answer.tasks === 1 ? tr("1 Aufgabe") : tr("{n} Aufgaben", { n: answer.tasks }),
    answer.files === 1 ? tr("1 Datei") : tr("{n} Dateien", { n: answer.files }),
  ];
  const where = answer.link ? ` ${tr("Der Verweis hängt jetzt daran.")}` : "";
  return `${tr("Als Notiz übergeben:")} ${parts.join(", ")}.${where}`;
}
