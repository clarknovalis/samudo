// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// A note shown rendered and edited in place (ADR 0058 §6), the same in
// the inspector and in a note block of a block perspective (ADR 0146 §3):
// the rendered text with a pencil; the pencil or a double click turns it
// into a field, an empty note is the field at once (or, `quiet`, a line
// that invites one), and leaving the field saves and shows it rendered
// again. A checkbox is ticked in the rendered text. Where the server
// names an editor, a button and Alt+Z in the field make a drawing and put
// its link where the cursor was (ADR 0150 §9).

import { change } from "./api.js";
import { titleOf } from "./comments.js";
import { $, el, icon } from "./dom.js";
import { drawOffered, newDrawing } from "./draw.js";
import { drawingLink, insertLink, isDrawKey } from "./drawing.js";
import { formatOf, richText } from "./rich.js";
import { state, update } from "./state.js";
import { tr } from "./i18n.js";

const PENCIL = ["M4 20h4L19 9l-4-4L4 16v4z", "M13.5 6.5l4 4"];

// The place whose note is being edited, and its write on the way.
let editing = null;
let saving = null;

// The note of the task or project `id` as this page has it.
const noteOf = (id) => (state.tasks.find((t) => t.id === id) ?? state.projects.find((p) => p.id === id))?.note ?? "";

// `key` names the place (one note may stand in two), `id` the project or
// task, `text` its note, `write(changes)` sends, `field` is the id of the
// field to type in.
export function noteEditor({ key, id, text, write, field, quiet = false }) {
  const start = () => {
    editing = key;
    update({});
    requestAnimationFrame(() => {
      const node = $(field);
      if (!node) return;
      node.focus();
      node.setSelectionRange(node.value.length, node.value.length);
    });
  };
  const open = editing === key;
  if (!text.trim() && !open && quiet) {
    return el("button", { type: "button", class: "link note-start", text: tr("Notiz schreiben"), onclick: start });
  }
  if (!text.trim() || open) {
    // The frame takes the focus, so the field saves and closes; the link
    // goes into the note as it is once the drawing is first saved.
    const draw = () => {
      const at = $(field)?.selectionEnd;
      newDrawing(id, titleOf(id), {
        onCreated: async (attachment) => {
          const now = noteOf(id);
          const link = drawingLink(await formatOf(now), attachment.id);
          await write([change.set(id, "note", insertLink(now, at, link))]);
        },
      });
    };
    const area = el("textarea", {
      id: field,
      rows: Math.max(6, Math.min(24, text.split("\n").length + 1)),
      "aria-label": tr("Notiz"),
      text,
      onchange: (event) => {
        saving = write([change.set(id, "note", event.target.value || null)]);
      },
      onblur: async () => {
        if (editing !== key) return;
        await saving;
        saving = null;
        editing = null;
        update({});
      },
      onkeydown: (event) => {
        if (!drawOffered() || !isDrawKey(event)) return;
        event.preventDefault();
        draw();
      },
    });
    if (!drawOffered()) return area;
    return el("div", { class: "note-edit" }, [
      area,
      el("button", {
        type: "button",
        text: tr("Zeichnung …"),
        title: tr("Neue Zeichnung an der Schreibmarke (Alt+Z)"),
        // The field keeps its focus and its cursor until the frame opens.
        onmousedown: (event) => event.preventDefault(),
        onclick: draw,
      }),
    ]);
  }
  return el(
    "div",
    {
      class: "note-view",
      ondblclick: (event) => {
        if (event.target.closest("a, input, summary, button")) return;
        start();
      },
    },
    [
      el(
        "button",
        {
          type: "button",
          class: "edit-toggle",
          title: tr("Bearbeiten (Doppelklick)"),
          "aria-label": tr("Notiz bearbeiten"),
          onclick: start,
        },
        icon(PENCIL),
      ),
      richText(text, { onText: (next) => write([change.set(id, "note", next)]) }),
    ],
  );
}
