// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// What a drawing is and where its editor may be (ADR 0150 §3, §5, §7):
// web/lib/drawing.js. Run by `make check` with node, no packages.

import assert from "node:assert/strict";

const root = new URL("../../", import.meta.url);
const { isDrawing, kindOf, editorsOf, choiceOf, kindsOffered, editorAt, drawingName, savedElsewhere, attachmentOf, isPicture, drawingLink, insertLink, isDrawKey } = await import(new URL("web/lib/drawing.js", root));

const svg = (name, media_type = "image/svg+xml") => ({ name, media_type });

// The same cases as samu-core's `is_drawing`.
assert.equal(isDrawing(svg("plan.excalidraw.svg")), true);
assert.equal(isDrawing(svg("Plan.Excalidraw.SVG", "image/svg+xml; charset=utf-8")), true);
assert.equal(isDrawing(svg("ä.excalidraw.svg")), true);
assert.equal(isDrawing(svg("plan.svg")), false);
assert.equal(isDrawing(svg("plan.excalidraw.svg", "image/png")), false);
assert.equal(isDrawing(svg(".excalidraw.svg")), false);
assert.equal(isDrawing(svg("")), false);
assert.equal(isDrawing(null), false);

// An editor needs an address of its own.
const here = "https://tasks.example";
assert.deepEqual(editorAt("https://draw.example/", here), {
  address: "https://draw.example/",
  origin: "https://draw.example",
});
assert.deepEqual(editorAt("http://127.0.0.1:8493/x/", here), {
  address: "http://127.0.0.1:8493/x/",
  origin: "http://127.0.0.1:8493",
});
assert.equal(editorAt(undefined, here), null);
assert.equal(editorAt("", here), null);
assert.equal(editorAt("not an address", here), null);
assert.equal(editorAt("https://tasks.example/draw/", here), null);
assert.equal(editorAt("javascript:alert(1)", here), null);
assert.equal(editorAt("data:text/html,x", here), null);
// Another port is another origin.
assert.notEqual(editorAt("https://tasks.example:8443/", here), null);

// A name from a title.
assert.equal(drawingName("Garten planen", "Drawing"), "Garten planen.excalidraw.svg");
assert.equal(drawingName("  a/b\\c: d?  ", "Drawing"), "a b c d.excalidraw.svg");
assert.equal(drawingName("", "Drawing"), "Drawing.excalidraw.svg");
assert.equal(drawingName("///", "Drawing"), "Drawing.excalidraw.svg");
assert.equal(drawingName("..versteckt", "Drawing"), "versteckt.excalidraw.svg");
assert.equal(drawingName("x".repeat(200), "Drawing"), `${"x".repeat(60)}.excalidraw.svg`);
assert.equal(isDrawing(svg(drawingName("Übung 🙂", "Drawing"))), true);

// A diagram is the second kind of drawing (§14).
assert.equal(kindOf(svg("plan.excalidraw.svg")), "sketch");
assert.equal(kindOf(svg("plan.drawio.svg")), "diagram");
assert.equal(kindOf(svg("Plan.DrawIO.SVG", "image/svg+xml; charset=utf-8")), "diagram");
assert.equal(kindOf(svg("plan.drawio.svg", "image/png")), null);
assert.equal(kindOf(svg(".drawio.svg")), null);
assert.equal(kindOf(svg("plan.drawio")), null);
assert.equal(kindOf(svg("plan.svg")), null);
assert.equal(kindOf(null), null);
assert.equal(isDrawing(svg("plan.drawio.svg")), true);
assert.equal(drawingName("Garten planen", "Drawing", "diagram"), "Garten planen.drawio.svg");
assert.equal(drawingName("", "Drawing", "diagram"), "Drawing.drawio.svg");
assert.equal(kindOf(svg(drawingName("Übung 🙂", "Drawing", "diagram"))), "diagram");

// The editors the server names, by kind.
const sketchAt = { address: "https://draw.example/", origin: "https://draw.example" };
const diagramAt = { address: "https://draw.example/drawio/", origin: "https://draw.example" };
const both = { draw_editor: sketchAt.address, diagram_editor: diagramAt.address };
assert.deepEqual(editorsOf(both, here), { sketch: sketchAt, diagram: diagramAt });
assert.deepEqual(editorsOf({ draw_editor: sketchAt.address }, here), { sketch: sketchAt });
assert.deepEqual(editorsOf({ diagram_editor: diagramAt.address }, here), { diagram: diagramAt });
assert.deepEqual(editorsOf({}, here), {});
assert.deepEqual(editorsOf(null, here), {});
// One at this page's own origin is none, the other stays.
assert.deepEqual(editorsOf({ draw_editor: `${here}/draw/`, diagram_editor: diagramAt.address }, here), {
  diagram: diagramAt,
});

// The user's choice: one kind, or all the server names.
assert.equal(choiceOf("sketch"), "sketch");
assert.equal(choiceOf("diagram"), "diagram");
assert.equal(choiceOf(null), null);
assert.equal(choiceOf(""), null);
assert.equal(choiceOf("both"), null);
assert.equal(choiceOf("toString"), null);
const two = editorsOf(both, here);
assert.deepEqual(kindsOffered(two, null), ["sketch", "diagram"]);
assert.deepEqual(kindsOffered(two, "sketch"), ["sketch"]);
assert.deepEqual(kindsOffered(two, "diagram"), ["diagram"]);
assert.deepEqual(kindsOffered({ sketch: sketchAt }, null), ["sketch"]);
// A choice the server no longer has an editor for does not take drawing away.
assert.deepEqual(kindsOffered({ sketch: sketchAt }, "diagram"), ["sketch"]);
assert.deepEqual(kindsOffered({}, "sketch"), []);

// Saved elsewhere: the attachment points at another file.
assert.equal(savedElsewhere("aa", { blob: "aa" }), false);
assert.equal(savedElsewhere("aa", { blob: "bb" }), true);
assert.equal(savedElsewhere("aa", undefined), false);

// The attachment behind a link or image of a rendered text (§9).
const A = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6c07";
const B = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6c08";
const files = [
  { id: A, name: "plan.excalidraw.svg", media_type: "image/svg+xml" },
  { id: B, name: "brief.pdf", media_type: "application/pdf" },
];
const at = (object, target = `samu:${A}`) => ({ class: "task", target, object });
assert.equal(attachmentOf(at({ id: A, kind: "attachment" }), files), files[0]);
assert.equal(attachmentOf(at({ id: B, kind: "attachment" }), files), files[1]);
// Another kind of object is never an attachment, whatever the target.
assert.equal(attachmentOf(at({ id: A, kind: "project" }), files), null);
assert.equal(attachmentOf({ ...at(undefined), task: A }, files), null);
// One this client does not know.
assert.equal(attachmentOf(at({ id: A, kind: "attachment" }), []), null);
// A tree from before the attachment was there: the target says it.
assert.equal(attachmentOf(at(undefined), files), files[0]);
assert.equal(attachmentOf(at(undefined, ` SAMU:${A.toUpperCase()} `), files), files[0]);
assert.equal(attachmentOf(at(undefined, "id:abc"), files), null);
assert.equal(attachmentOf(at(undefined, `samu:${A}/x`), files), null);
// Only what the server classed as a link into the account.
assert.equal(attachmentOf({ class: "web", target: `samu:${A}` }, files), null);
assert.equal(attachmentOf(null, files), null);

assert.equal(isPicture(files[0]), true);
assert.equal(isPicture({ media_type: "Image/PNG" }), true);
assert.equal(isPicture(files[1]), false);
assert.equal(isPicture(null), false);

// The link of a new drawing, and where it goes (§9).
assert.equal(drawingLink("markdown", A), `![](samu:${A})`);
assert.equal(drawingLink("org", A), `[[samu:${A}]]`);
assert.equal(insertLink("", 0, "L"), "L");
assert.equal(insertLink("ab", 1, "L"), "a\nL\nb");
assert.equal(insertLink("a\nb", 2, "L"), "a\nL\nb");
assert.equal(insertLink("a\n\nb", 2, "L"), "a\nL\nb");
assert.equal(insertLink("ab", 2, "L"), "ab\nL");
assert.equal(insertLink("ab", 0, "L"), "L\nab");
// A text that got shorter meanwhile, and no cursor at all: the end.
assert.equal(insertLink("ab", 99, "L"), "ab\nL");
assert.equal(insertLink("ab", undefined, "L"), "ab\nL");
assert.equal(insertLink(null, 0, "L"), "L");

const key = (over) => ({ altKey: true, ctrlKey: false, metaKey: false, shiftKey: false, code: "KeyZ", ...over });
assert.equal(isDrawKey(key()), true);
assert.equal(isDrawKey(key({ key: "Ω" })), true);
assert.equal(isDrawKey(key({ altKey: false })), false);
assert.equal(isDrawKey(key({ ctrlKey: true })), false);
assert.equal(isDrawKey(key({ code: "KeyY" })), false);

console.log("drawing: ok");
