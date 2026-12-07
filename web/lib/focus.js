// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The focus under the logo (ADR 0155 §7): a blue section "Focus: XY" with
// a button that widens; the folded sidebar shows only 🎯, a click widens.
// What a focus shows is computed by the server (`focus=`); this page only
// names the choice and keeps it in this browser.

import { openObject } from "./address.js";
import { $, el, replace } from "./dom.js";
import { focusOf } from "./jump.js";
import { chooseFocus, state } from "./state.js";
import { tr } from "./i18n.js";

const ICONS = { folder: "📁", project: "", tag: "@" };

// Whether the scope shows the focused object; a folder or project the
// scope hides leaves every view empty, and the bar says why (§6).
function hidden(focus) {
  if (!focus || !state.session) return false;
  if (focus.kind === "project") return !state.projectStatuses.some((p) => p.project.id === focus.object.id);
  if (focus.kind === "folder") return !state.shownFolders.includes(focus.object.id);
  return false;
}

export function renderFocus() {
  const bar = $("focus-bar");
  const focus = focusOf(state.focus, state);
  document.body.classList.toggle("focused", Boolean(state.focus));
  bar.hidden = !state.focus;
  if (!state.focus) return;
  const title = focus ? focus.object.title : "…";
  const icon = focus ? focus.object.icon || ICONS[focus.kind] : "";
  const name = `${icon ? `${icon} ` : ""}${title}`;
  const widen = tr("Fokus aufheben (W)");
  replace(
    bar,
    el("button", {
      type: "button",
      class: "focus-mark",
      text: "🎯",
      title: `${tr("Fokus: {title}", { title: name })} · ${widen}`,
      "aria-label": widen,
      onclick: () => chooseFocus(null),
    }),
    el("span", { class: "focus-text" }, [
      el("span", { class: "focus-label", text: tr("Fokus:") }),
      el("button", {
        type: "button",
        class: "focus-name",
        text: name,
        title: tr("{title} öffnen", { title: name }),
        disabled: !focus,
        onclick: () => focus && openObject(focus.object.id),
      }),
      hidden(focus) ? el("span", { class: "focus-hidden", text: tr("vom Scope verborgen") }) : null,
    ]),
    el("button", {
      type: "button",
      class: "focus-widen",
      text: "✕",
      title: widen,
      "aria-label": widen,
      onclick: () => chooseFocus(null),
    }),
  );
}
