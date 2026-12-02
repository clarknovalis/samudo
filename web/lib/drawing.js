// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// What a drawing is and of which kind, where its editor may be, and which
// attachment a text shows as a picture (ADR 0150 §3, §5, §7, §9, §14).
// No DOM in here: web/tests/drawing.mjs runs it with node.

// The kinds of drawing and what the name of each ends in: an SVG that
// carries its scene or its diagram (samu-core, `drawing::DrawingKind`).
// Each kind has an editor of its own (§14).
export const KINDS = { sketch: ".excalidraw.svg", diagram: ".drawio.svg" };
export const DRAWING_SUFFIX = KINDS.sketch;
export const DRAWING_TYPE = "image/svg+xml";

// The kind of drawing an attachment is, "sketch" or "diagram", or null:
// the name decides together with the type, any other SVG is a picture.
export function kindOf(attachment) {
  const name = String(attachment?.name ?? "").toLowerCase();
  const type = String(attachment?.media_type ?? "").split(";")[0].trim().toLowerCase();
  if (type !== DRAWING_TYPE) return null;
  for (const [kind, suffix] of Object.entries(KINDS)) {
    if (name.length > suffix.length && name.endsWith(suffix)) return kind;
  }
  return null;
}

// Whether an attachment is a drawing.
export function isDrawing(attachment) {
  return kindOf(attachment) !== null;
}

// Where the editor is, as { address, origin }, or null: none named, an
// address that is none, or one at this page's own origin. The frame runs
// scripts and keeps its origin, which is safe only while that is not ours.
export function editorAt(address, here) {
  if (!address) return null;
  let url;
  try {
    url = new URL(address);
  } catch {
    return null;
  }
  if (!/^https?:$/.test(url.protocol)) return null;
  if (url.origin === "null" || url.origin === here) return null;
  return { address: url.href, origin: url.origin };
}

// The editors the server names, by kind, each as `editorAt` gives it:
// `draw_editor` is the one for sketches, `diagram_editor` the one for
// diagrams (§14). A kind without a usable address is not in it.
export function editorsOf(session, here) {
  const named = { sketch: session?.draw_editor, diagram: session?.diagram_editor };
  const editors = {};
  for (const kind of Object.keys(KINDS)) {
    const at = editorAt(named[kind], here);
    if (at) editors[kind] = at;
  }
  return editors;
}

// What a browser keeps as the user's choice among the kinds: "sketch",
// "diagram", or null for all the server names (§14).
export function choiceOf(raw) {
  return Object.hasOwn(KINDS, raw ?? "") ? raw : null;
}

// The kinds a new drawing may be of: those with an editor, only the
// chosen one if the user chose and the server still names its editor.
// The choice is about new drawings; one that is there opens in the
// editor of its kind.
export function kindsOffered(editors, choice) {
  const kinds = Object.keys(KINDS).filter((kind) => editors[kind]);
  return kinds.includes(choice) ? [choice] : kinds;
}

// The file name of a new drawing of `kind` on something titled `title`:
// nothing a file system or a link would stumble over, and not endless.
export function drawingName(title, fallback, kind = "sketch") {
  const clean = String(title ?? "")
    .replace(/[\u0000-\u001f\u007f/\\:*?"<>|]+/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/^\.+/, "");
  const stem = [...clean].slice(0, 60).join("").trim() || fallback;
  return `${stem}${KINDS[kind]}`;
}

// Whether someone else saved since this drawing was loaded: the
// attachment points at another file than the one the frame started from
// or last wrote. One that is gone is no conflict; the write says so.
export function savedElsewhere(base, attachment) {
  return Boolean(attachment) && attachment.blob !== base;
}

const SAMU_TARGET = /^samu:([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})$/i;

// The attachment a link or image of a rendered text leads to, among
// `attachments`, or null (§9). The tree names it as `object`. A tree made
// before the attachment was there names nothing; then the target itself
// says which one, so a text need not be rendered again.
export function attachmentOf(inline, attachments) {
  if (inline?.class !== "task" || inline.task) return null;
  let id;
  if (inline.object) {
    if (inline.object.kind !== "attachment") return null;
    id = inline.object.id;
  } else {
    id = SAMU_TARGET.exec(String(inline.target ?? "").trim())?.[1].toLowerCase();
  }
  if (!id) return null;
  return attachments.find((a) => a.id === id) ?? null;
}

// Whether an attachment is shown as a picture.
export function isPicture(attachment) {
  return String(attachment?.media_type ?? "").trim().toLowerCase().startsWith("image/");
}

// The link that shows the attachment `id` as a picture in a text of
// `format` (§9).
export function drawingLink(format, id) {
  return format === "org" ? `[[samu:${id}]]` : `![](samu:${id})`;
}

// `text` with `link` at `at`, on a line of its own; past the end is the
// end. Nothing of the text is replaced.
export function insertLink(text, at, link) {
  const whole = String(text ?? "");
  const place = Number.isInteger(at) ? Math.max(0, Math.min(at, whole.length)) : whole.length;
  const before = whole.slice(0, place);
  const after = whole.slice(place);
  const lead = before && !before.endsWith("\n") ? "\n" : "";
  const trail = after && !after.startsWith("\n") ? "\n" : "";
  return `${before}${lead}${link}${trail}${after}`;
}

// Whether a key in a text field asks for a new drawing: Alt+Z, by the
// place of the key, since Alt changes the letter on some keyboards. Alt,
// because a browser keeps Ctrl with most letters for itself.
export function isDrawKey(event) {
  return event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey && event.code === "KeyZ";
}
