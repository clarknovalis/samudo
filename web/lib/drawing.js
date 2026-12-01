// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// What a drawing is, where its editor may be, and which attachment a text
// shows as a picture (ADR 0150 §3, §5, §7, §9).
// No DOM in here: web/tests/drawing.mjs runs it with node.

// What the name of a drawing ends in: an SVG that carries its scene
// (samu-core, `drawing::DRAWING_SUFFIX`).
export const DRAWING_SUFFIX = ".excalidraw.svg";
export const DRAWING_TYPE = "image/svg+xml";

// Whether an attachment is a drawing: the name decides together with the
// type, any other SVG is a picture.
export function isDrawing(attachment) {
  const name = String(attachment?.name ?? "").toLowerCase();
  const type = String(attachment?.media_type ?? "").split(";")[0].trim().toLowerCase();
  return type === DRAWING_TYPE && name.length > DRAWING_SUFFIX.length && name.endsWith(DRAWING_SUFFIX);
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

// The file name of a new drawing on something titled `title`: nothing a
// file system or a link would stumble over, and not endless.
export function drawingName(title, fallback) {
  const clean = String(title ?? "")
    .replace(/[\u0000-\u001f\u007f/\\:*?"<>|]+/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/^\.+/, "");
  const stem = [...clean].slice(0, 60).join("").trim() || fallback;
  return `${stem}${DRAWING_SUFFIX}`;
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
