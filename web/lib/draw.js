// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// Making and editing a drawing (ADR 0150 §4, §6–§8, §14): the editor is a
// page of another origin, one for each kind of drawing, opened in a frame over this one and spoken to in
// messages. This page reads the file and writes it; the frame gets the
// drawing and gives one back, and sees no address and no session of this
// server.
//
// What comes back is stored as a file and never run: a blob is served
// sandboxed and shown in an <img>.

import { api, change } from "./api.js";
import { attachmentFor, attachmentsOf } from "./comments.js";
import { el } from "./dom.js";
import { DRAWING_TYPE, choiceOf, drawingName, editorsOf, kindOf, kindsOffered, savedElsewhere } from "./drawing.js";
import { lang, tr } from "./i18n.js";
import { info } from "./message.js";
import { state, update } from "./state.js";

// The protocol this page speaks, and what every message of it carries.
const FRAME = "draw";
const VERSION = 1;

// How long the editor may take to say `ready` before the page says that
// it does not answer.
const PATIENCE = 15_000;

// The one drawing open, or null: { kind, attachment, base, owner, title,
// svg, origin, frame, overlay, wait, loaded, timer, hidden, busy }. One that
// is being made has no `attachment` until its first save.
let session = null;
// Set while a drawing is being fetched for the frame, so that a second
// click opens nothing twice.
let opening = false;
// Set while the dialog asks which kind a new drawing is to be.
let choosing = false;

// The editors this page may open, by kind: those the server names.
const editors = () => editorsOf(state.session, location.origin);

// Which kinds the user wants offered for a new drawing (§14): kept in
// this browser like the theme, never synced.
const CHOICE_KEY = "samu.draw";

export function drawChoice() {
  try {
    return choiceOf(localStorage.getItem(CHOICE_KEY));
  } catch {
    return null;
  }
}

function setDrawChoice(choice) {
  try {
    if (choice) localStorage.setItem(CHOICE_KEY, choice);
    else localStorage.removeItem(CHOICE_KEY);
  } catch {
    // Private mode: nothing is kept, and all kinds stay on offer.
  }
  update({});
}

// The kinds a new drawing may be of here.
const offered = () => kindsOffered(editors(), drawChoice());

// Whether drawing is offered at all: the server names an editor this page
// may open.
export function drawOffered() {
  return offered().length > 0;
}

// Whether there is anything to choose: the server names both editors.
export function drawChoiceOffered() {
  const named = editors();
  return Boolean(named.sketch && named.diagram);
}

// Whether `attachment` can be opened in an editor: a drawing whose kind
// the server names one for, whatever the user offers for new ones.
export function drawable(attachment) {
  const kind = kindOf(attachment);
  return kind !== null && Boolean(editors()[kind]);
}

// Whether this session may put a new file under `attachment`: a drawing,
// an editor, and written by a session of this kind; the server refuses a
// new file for any other (ADR 0150 §6, §8). One without an author counts
// as a person's.
export function editable(attachment) {
  const kind = attachment?.created_by?.kind ?? "human";
  return drawable(attachment) && kind === (state.session?.kind ?? "human");
}

// A new drawing on `owner` (a task or project) titled `title`: with one
// kind on offer the frame opens empty; with two, a dialog asks which, and
// offers the drawings `owner` already has (§14). Nothing is made until
// the first save; `onCreated` gets the attachment that save made, once,
// to put its link into a text (§9).
export async function newDrawing(owner, title, { onCreated } = {}) {
  if (session || opening || choosing) return;
  const kinds = offered();
  if (!kinds.length) return;
  let kind = kinds[0];
  if (kinds.length > 1) {
    choosing = true;
    let chosen;
    try {
      chosen = await choose(kinds, attachmentsOf(owner).filter(editable));
    } finally {
      choosing = false;
    }
    if (!chosen) return;
    if (chosen.attachment) {
      await openDrawing(chosen.attachment);
      return;
    }
    kind = chosen.kind;
  }
  const at = editors()[kind];
  if (!at) return;
  raise(at, { kind, attachment: null, base: null, owner, title, svg: null, onCreated }, NEW[kind]());
}

// What a new drawing of each kind is called.
const NEW = { sketch: () => tr("Neue Skizze"), diagram: () => tr("Neues Diagramm") };

// The dialog of the one button: a new drawing of one of `kinds`, or one
// of `drawings` that are there. Answers { kind }, { attachment } or null.
function choose(kinds, drawings) {
  return new Promise((resolve) => {
    const before = document.activeElement;
    const done = (choice) => {
      window.removeEventListener("keydown", onKey, true);
      overlay.remove();
      if (!choice && before?.isConnected) before.focus();
      resolve(choice);
    };
    // Every key stays in the dialog; Enter, Space and Tab still work the
    // buttons.
    const onKey = (event) => {
      event.stopPropagation();
      if (event.key === "Escape") {
        event.preventDefault();
        done(null);
      }
    };
    const fresh = kinds.map((kind) =>
      el("button", { type: "button", class: "primary", text: NEW[kind](), onclick: () => done({ kind }) }),
    );
    const box = el("div", { class: "box draw-choose", role: "dialog", "aria-modal": "true", "aria-label": tr("Zeichnung") }, [
      el("div", { class: "actions" }, [
        ...fresh,
        el("button", { type: "button", text: tr("Abbrechen"), onclick: () => done(null) }),
      ]),
      drawings.length ? el("p", { class: "quiet", text: tr("Oder eine vorhandene bearbeiten:") }) : null,
      drawings.length
        ? el(
            "ul",
            {},
            drawings.map((attachment) =>
              el("li", {}, el("button", { type: "button", class: "link", text: attachment.name, onclick: () => done({ attachment }) })),
            ),
          )
        : null,
    ]);
    const overlay = el("div", { class: "overlay" }, [box]);
    overlay.addEventListener("click", (event) => {
      if (event.target === overlay) done(null);
    });
    window.addEventListener("keydown", onKey, true);
    document.body.append(overlay);
    fresh[0].focus();
  });
}

// The choice among the kinds, for the settings page: only in this
// browser, and only about new drawings.
export function drawPane() {
  const choice = drawChoice();
  const option = (value, text) =>
    el("label", { class: "toggle" }, [
      el("input", { type: "radio", name: "draw-kinds", checked: choice === value, onchange: () => setDrawChoice(value) }),
      el("span", { text }),
    ]);
  return el("div", { class: "draw-settings", role: "radiogroup", "aria-label": tr("Neue Zeichnungen") }, [
    el("p", {
      class: "quiet",
      text: tr("Nur in diesem Browser. Eine vorhandene Zeichnung öffnet immer der Editor ihrer Art."),
    }),
    option(null, tr("Skizze und Diagramm: der Knopf fragt")),
    option("sketch", tr("Nur Skizzen (Excalidraw)")),
    option("diagram", tr("Nur Diagramme (draw.io)")),
  ]);
}

// Opens the drawing `attachment` in the frame of the editor of its kind,
// on its file as it is.
export async function openDrawing(attachment) {
  if (session || opening) return;
  const kind = kindOf(attachment);
  const at = editors()[kind];
  if (!at) return;
  // Read before anything opens: a file that cannot be read is no empty
  // drawing.
  opening = true;
  let svg;
  try {
    const response = await fetch(api.blobUrl(attachment.blob));
    if (!response.ok) throw new Error(`${response.status}`);
    svg = await response.text();
  } catch (error) {
    update({ message: tr("Zeichnung nicht geladen: {reason}", { reason: error.message }) });
    return;
  } finally {
    opening = false;
  }
  raise(at, { kind, attachment: attachment.id, base: attachment.blob, owner: attachment.owner, svg }, attachment.name);
}

// Puts the frame over the page and waits for the editor's `ready`.
function raise({ address, origin }, drawn, title) {
  const frame = el("iframe", {
    src: address,
    title,
    sandbox: "allow-scripts allow-same-origin",
    allow: "clipboard-read; clipboard-write",
    referrerpolicy: "no-referrer",
  });
  const said = el("p", { text: tr("Der Editor lädt …") });
  const cancel = el("button", { type: "button", text: tr("Abbrechen"), onclick: () => shut() });
  const wait = el("div", { class: "draw-wait" }, [said, cancel]);
  const overlay = el(
    "div",
    { class: "draw-frame", role: "dialog", "aria-modal": "true", "aria-label": tr("Zeichnung bearbeiten") },
    [frame, wait],
  );
  // Nothing behind the frame takes a key or the focus while it is open.
  const hidden = [...document.body.children].filter((node) => !node.inert);
  for (const node of hidden) node.inert = true;

  session = { ...drawn, origin, frame, overlay, wait, loaded: false, hidden, busy: false };
  session.timer = setTimeout(() => {
    said.textContent = tr("Der Editor unter {address} antwortet nicht.", { address });
  }, PATIENCE);
  window.addEventListener("message", onMessage);
  window.addEventListener("popstate", askClose);
  document.addEventListener("keydown", onKey, true);
  document.body.append(overlay);
  cancel.focus();
}

// A message of this protocol to the frame, and to nobody else: the
// editor's origin is named, so a frame that went elsewhere gets nothing.
function send(type, body = {}) {
  session.frame.contentWindow?.postMessage({ frame: FRAME, version: VERSION, type, ...body }, session.origin);
}

function onMessage(event) {
  // Only the frame this page opened, and only while it is the editor's
  // page: a window of another origin says nothing here.
  if (!session || event.source !== session.frame.contentWindow || event.origin !== session.origin) return;
  const message = event.data;
  if (!message || message.frame !== FRAME || typeof message.type !== "string") return;
  switch (message.type) {
    case "ready":
      if (session.loaded) return;
      if (!Array.isArray(message.versions) || !message.versions.includes(VERSION)) {
        shut();
        update({ message: tr("Der Editor für Zeichnungen spricht nicht Version {version} des Protokolls.", { version: VERSION }) });
        return;
      }
      // A page that says what it draws, and it is the other kind: the
      // two addresses are mixed up, and its file would get the wrong
      // name (§14). One that says nothing is taken at its address.
      if (typeof message.kind === "string" && message.kind !== session.kind) {
        const { address } = editors()[session.kind] ?? {};
        shut();
        update({ message: tr("Der Editor unter {address} ist für eine andere Art von Zeichnung.", { address: address ?? "?" }) });
        return;
      }
      send("load", { svg: session.svg, theme: theme(), language: lang() });
      return;
    case "loaded":
      if (message.ok !== true) {
        // Never an empty drawing over one that could not be read.
        shut();
        update({
          message: tr("Die Zeichnung lässt sich nicht öffnen: {reason}", { reason: message.error ?? "?" }),
        });
        return;
      }
      clearTimeout(session.timer);
      session.loaded = true;
      session.svg = null;
      session.wait.remove();
      // Else the first key goes nowhere.
      session.frame.focus();
      return;
    case "save":
      keep(message.svg);
      return;
    case "close":
      shut();
      return;
    default:
  }
}

// Stores what the editor saved. The frame stays open; the next save is
// compared with the file this one wrote. The first save of a new drawing
// makes its attachment.
async function keep(svg) {
  const current = session;
  if (current.busy) {
    send("saved", { ok: false, error: tr("Die Speicherung davor läuft noch.") });
    return;
  }
  if (typeof svg !== "string" || !svg) {
    send("saved", { ok: false, error: tr("Der Editor hat keine Zeichnung geschickt.") });
    return;
  }
  current.busy = true;
  try {
    let as = "same";
    if (current.attachment !== null) {
      const stored = state.attachments.find((a) => a.id === current.attachment);
      // Someone else saved in between: asked before anything is written
      // (§7). The editor waits for its answer meanwhile.
      if (savedElsewhere(current.base, stored)) as = await ask(current);
    }
    if (session !== current) return;
    if (as === "none") {
      send("saved", { ok: false, conflict: true, error: tr("Nicht gespeichert: inzwischen anders geändert.") });
      return;
    }
    await store(current, svg, as === "copy");
    if (session !== current) return;
    send("saved", { ok: true });
    update({ message: info(tr("Zeichnung gespeichert")) });
  } catch (error) {
    if (session === current) send("saved", { ok: false, error: error.message });
  } finally {
    current.busy = false;
  }
}

// The file up, then the attachment: a new one for a drawing that has
// none or is kept beside the other writer's, else the same one on its new
// file (§6).
async function store(current, svg, copy) {
  const fresh = current.attachment === null || copy;
  const known = state.attachments.find((a) => a.id === current.attachment);
  const name = fresh && known ? known.name : drawingName(current.title, tr("Zeichnung"), current.kind);
  const made = await attachmentFor(current.owner, new File([svg], name, { type: DRAWING_TYPE }));
  // A file that was here before under another type keeps that type, and
  // would be no drawing.
  if (kindOf(made) !== current.kind) throw new Error(tr("Die Datei gilt dem Server nicht als Zeichnung ({type}).", { type: made.media_type }));
  if (fresh) {
    await api.write([change.create("attachment", made)]);
    const first = current.attachment === null;
    current.attachment = made.id;
    // The drawing is saved either way; a link that could not be set is
    // said, and the drawing is among the attachments.
    if (first && current.onCreated) {
      try {
        await current.onCreated(made);
      } catch (error) {
        update({ message: tr("Zeichnung gespeichert, der Link nicht gesetzt: {reason}", { reason: error.message }) });
      }
    }
  } else {
    await api.write([change.set(current.attachment, "blob", made.blob)]);
  }
  current.base = made.blob;
}

// Asks over the frame what to do with a drawing someone else saved
// meanwhile: "over" writes over theirs, "copy" keeps this one beside it,
// "none" leaves it unsaved.
function ask(current) {
  return new Promise((resolve) => {
    const answer = (as) => {
      bar.remove();
      current.frame.focus();
      resolve(as);
    };
    const button = (text, as) => el("button", { type: "button", text, onclick: () => answer(as) });
    const first = button(tr("Als zweite Zeichnung behalten"), "copy");
    const bar = el("div", { class: "draw-ask", role: "alertdialog", "aria-label": tr("Inzwischen anders geändert") }, [
      el("p", { text: tr("Diese Zeichnung wurde inzwischen woanders gespeichert.") }),
      first,
      button(tr("Überschreiben"), "over"),
      button(tr("Nicht speichern"), "none"),
    ]);
    current.overlay.append(bar);
    first.focus();
  });
}

// Asks the editor to close; it asks about unsaved work itself and answers
// `close`. An editor that has not loaded has nothing to lose.
function askClose() {
  if (!session) return;
  if (session.loaded) send("close");
  else shut();
}

function onKey(event) {
  // Keys in the frame never get here. One on this page belongs to nothing
  // behind the frame.
  event.stopPropagation();
  if (event.key === "Escape") {
    event.preventDefault();
    askClose();
  }
}

// Takes the frame away and draws the page as it now is.
function shut() {
  if (!session) return;
  const closed = session;
  session = null;
  clearTimeout(closed.timer);
  window.removeEventListener("message", onMessage);
  window.removeEventListener("popstate", askClose);
  document.removeEventListener("keydown", onKey, true);
  closed.overlay.remove();
  for (const node of closed.hidden) node.inert = false;
  update({});
}

// The theme this page is drawn in, for the editor's own look. The file
// stays white (§5).
function theme() {
  const chosen = document.documentElement.dataset.theme;
  if (chosen === "light" || chosen === "dark") return chosen;
  return matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

// Leaving the page with a drawing open: the browser asks, in its own
// words. Whether there is unsaved work only the editor knows.
window.addEventListener("beforeunload", (event) => {
  if (!session?.loaded) return;
  event.preventDefault();
  event.returnValue = "";
});
