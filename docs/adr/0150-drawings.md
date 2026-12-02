---
number: 0150
title: Drawings – an optional editor in a frame, the drawing as an attachment, a picture in the note
status: accepted
date: 2026-12-01
adds_to: ["0025", "0039", "0058"]
---

# 0150 – Drawings

## Context

A sketch says some things faster than a paragraph: a floor plan, a
sequence, a layout. The wish is to draw inside samudo and to see the
drawing where the text is.

The sibling project catastr has decided the same for its notes. Its
editor is Excalidraw (MIT), not built into the product but served as a
static page of its own, `drawframe`, that a host opens in a frame and
talks to with `postMessage`. A drawing is a file `.excalidraw.svg`: an
SVG that every viewer shows as a picture and that carries its scene, so
the editor can open it again. Fonts are inside the file, the background
is white, and a drawing without a raster image is around 9 KB.

What samudo has:

- An attachment is a file on a task, a project or a comment (0039 §5).
  The file is a blob named by its SHA-256 and never changes; of an
  attachment only `name` can be set.
- The web UI shows an attachment of type `image/…` as a picture. A blob
  goes out with `sandbox` in its policy, which an `<img>` and a `fetch`
  do not mind.
- The web UI has no dependency and no build step, and its
  Content-Security-Policy is a constant: `default-src 'none'`, no
  `frame-src`.
- A rendered note never loads an image; it shows a link (0058 §3).
- There is one precedent for a function that not every installation
  wants: the transcript service (0140). One setting at the server turns
  it on, `GET /session` says whether it is there, and a client offers it
  only then.

Not everyone who hosts samudo wants drawings, and nobody should get a
megabyte-sized editor, a build step or an address of somebody else's
server because of them.

## Decision

1. **An optional editor, configured at the server.** One setting,
   `SAMU_DRAW_EDITOR` (`--draw-editor`): the address of a page that
   speaks the protocol of §4. It must be an `http` or `https` address
   with a host; anything else and the server does not start. There is no
   default. Without it nothing changes: no button, no frame, the policy
   as it is today.
2. **`GET /session` carries `draw_editor`**, the address, absent without
   the setting. A client offers drawing only then. `samu session` shows
   it. A new version of `samu-api` with a fixture.
3. **The policy allows the frame only when there is an editor.** With
   the setting, the web UI's Content-Security-Policy gains
   `frame-src <origin of the editor>`; without it, it stays without
   `frame-src`. The policy is built once at start and no longer a
   constant. An editor at the server's own origin is refused by the web
   UI: the frame would then share its cookies.
4. **The protocol is version 1 of `drawframe`**, unchanged: `ready`,
   `load`, `loaded`, `save`, `saved`, `close`. The host reads and writes
   the file; the editor never sees a token, stores nothing and talks to
   no server but its own. The frame gets
   `sandbox="allow-scripts allow-same-origin"`; messages are taken only
   from the frame's own window at the editor's origin and sent only
   there. Any page that speaks this protocol can be the editor.
5. **A drawing is an attachment** whose name ends in `.excalidraw.svg`,
   with the type `image/svg+xml`. It is shown as a picture like any
   image attachment, also where there is no editor, and in the dark
   theme inverted (the file stays white). A blob that is an SVG goes
   out with `style-src 'unsafe-inline'` beside `default-src 'none'` and
   `sandbox`, so that it looks the same opened as a document as it does
   in an `<img>`; a style can load nothing under that policy.
6. **Saving puts a new file under the same attachment.** For an
   attachment whose name ends in `.excalidraw.svg`, `blob` becomes a
   field that `set` may change, to a blob that is already there; the
   server sets `size` from the file. Every other attachment keeps its
   file as before (0039 §5). The rule that only a session of the kind
   that wrote an attachment changes it stays. The limits for blobs
   apply.
7. **Two writers: the later one wins, but is asked first.** There are no
   versions of an attachment. Before a save the web UI compares the
   attachment's `blob` with the one it loaded; if someone else saved in
   between, it answers the editor with `saved { ok: false, conflict }`
   and offers to overwrite or to keep this drawing as a second
   attachment. Without that question last-writer-wins on `blob` holds,
   as on every field.
8. **Web, first stage: the attachment.** With an editor: "Drawing" beside
   the upload of a task or project opens an empty frame, and the first
   save uploads the file and creates the attachment, named after the
   task; "Edit drawing" at a drawing opens it. The frame stays open
   after a save. The module follows catastr's `draw.js`; nothing of
   Excalidraw comes into the repository or the binary.
9. **Second stage: the picture in the note.** A link or image in a note
   or comment whose target is `samu:<id>` of an image attachment is
   shown as that picture: `![](samu:<id>)` in Markdown, `[[samu:<id>]]`
   in Org. The tree carries the attachment as `object` (0077); the
   client takes the file from the attachment as it knows it, so a saved
   drawing shows without rendering the text again. Every other image
   stays a link (0058 §3): nothing is loaded from outside. A drawing
   shown this way carries "Edit drawing" where its attachment does (§6,
   §8). In the editor of a note and in the field of a comment, new or
   edited, a button and Alt+Z create a drawing on the task or project
   the text belongs to and put the link where the cursor was. A new
   version of `samu-api`.
10. **App: shows, does not draw.** A drawing is a picture among the
    attachments and in the note. Neither is built: the app cannot turn
    an SVG into a picture yet, and how it will is still to be decided.
11. **CLI.** `samu attach` takes a drawing as it takes any file.
    `samu attach --replace <attachment> <file>` puts a new file under a
    drawing (§6), so the change is not only in the web UI.
12. **Where the editor comes from.** `drawframe` is published as its own
    repository under MIT, apart from samudo: a static page, built once,
    served by any web server. The documentation says how to serve it and
    which setting names it. samudo ships no editor and names no public
    instance: a drawing leaves the browser only for an address the
    operator chose.
13. **The replica on a computer** serves the web UI too. It passes on
    the server's `draw_editor` in its own `/session` and builds its
    policy from it; while it has not heard from the server, there is no
    drawing. A local profile is a server of its own: started without
    options, it reads `SAMU_DRAW_EDITOR` and `SAMU_DIAGRAM_EDITOR` from
    its environment, like every other service a server may use.
14. **Two editors, a sketch and a diagram, one button.**
    Asked for on 02.12.2026, after catastr's study of draw.io in embed mode
    (catastr `specs/studien/2026-12-02-drawio-embed.org`; the same
    change there is catastr ADR 0117 §9): draw.io beside Excalidraw,
    each user choosing both or one.
    - *Two kinds of attachment.* A sketch ends in `.excalidraw.svg`
      (§5), a diagram in `.drawio.svg`. §5 to §7 and §11 hold for both:
      shown as a picture, the file replaceable under the same
      attachment, the question before overwriting. An existing drawing
      opens in the editor of its kind; only a new one asks which.
    - *One protocol.* drawframe gets a second page that speaks version 1
      of §4 outward and draw.io's embed protocol inward, to a pinned copy
      of draw.io's static files beside it (Apache 2.0). samudo still
      speaks one protocol and knows draw.io only as a suffix and an
      address; §12 holds for both pages: samudo ships neither and names
      no public instance.
    - *The server names the editors.* Beside `SAMU_DRAW_EDITOR`, which
      stays the sketch editor, `SAMU_DIAGRAM_EDITOR`
      (`--diagram-editor`) names the diagram page, with the same check
      at start (§1). `GET /session` carries both (§2, a new version of
      `samu-api` with a fixture), the policy allows the frame for each
      origin named (§3), the replica passes both on (§13).
    - *The user picks among them*: "sketch", "diagram" or both, on the
      settings page; unset means all the server names.
    - *One button.* "Drawing" beside the upload, in the note's editor
      and in a comment's field (§8, §9): with one kind on offer it opens
      that editor on a new drawing, as today; with two a small dialog
      offers "New sketch", "New diagram", and below them the drawings
      the task or project already has, each in its own editor. "Edit
      drawing" at a drawing stays without a dialog. Alt+Z opens the
      same as the button.
    - *A page may say its kind.* drawframe's `ready` carries `kind`,
      `sketch` or `diagram`. Where it does and it is not the kind the
      address was named for, the web UI closes the frame and says so:
      two mixed-up settings would otherwise store a sketch under a
      diagram's name. A page that says nothing is taken at its address.

    The user's choice is kept in the browser, as the theme is (decided
    02.12.2026); a setting of the account, which would follow the user
    to every device and app, was the alternative.

## Consequences

- A build without the setting behaves exactly as before; the feature
  costs a self-hoster nothing but the lines in the binary.
- `samu-api`: `SessionInfo.draw_editor` and a fixture in the first
  stage; the attachment in a rendered tree in the second;
  `SessionInfo.diagram_editor` and a fixture with §14.
- No migration: `blob` and `size` are columns already.
- A replaced file stays in the blob store with nothing pointing at it.
  Cleaning up orphaned blobs is still open (0039 §8), and drawings make
  it more pressing, though each is small.
- The editor is a second origin that runs script beside the web UI, in a
  frame that can read nothing of samudo. Whoever serves the editor can
  see what is drawn; that is why the operator names it.
- Without a connection to the editor there is no drawing, only looking.
- An older client takes a replaced file like any other update: clients
  receive whole objects, not single fields.

## Changes

- 2026-12-01: accepted. The replica follows the server (§13); the
  question before overwriting (§7), the link by id (§9) and a
  changeable file for drawings only (§6) stand as drafted.
- 2026-12-01: §7 had the web UI answer `saved { ok: false, conflict }`
  at once and then offer the choice. As built, the editor waits for its
  answer while the question is open: `ok` after "keep as a second
  drawing" or "overwrite", `ok: false` with `conflict` after "do not
  save". Consequences asked to check older clients before the first
  drawing is saved; the code settles it.
- 2026-12-01: §9 gains "Edit drawing" at the picture in the text, and
  the button and Alt+Z in a comment's field as well as in the note's
  editor; the drawing hangs on the task or project, never on the
  comment. §10 said the app shows a drawing from the second stage on;
  it shows none so far, as an attachment or in a text, because nothing
  in it reads SVG.
- 2026-12-02: §14 is accepted: draw.io beside Excalidraw, a diagram
  `.drawio.svg` beside the sketch, `SAMU_DIAGRAM_EDITOR` beside
  `SAMU_DRAW_EDITOR`, the user's choice in the browser, one button with a
  dialog when both are on offer. Before, there was one editor and one
  kind of drawing.
- 2026-12-02: §14 is built. Added while building: the web UI checks
  the `kind` a page names in `ready`. The user's choice is a section of
  the settings page that shows only where the server names both
  editors, and it narrows what a new drawing may be; a drawing that is
  there stays editable in the editor of its kind.
- 2026-12-02: §5 lets an SVG blob keep its own styles. A diagram places
  its text with `style` attributes in a `foreignObject`; opened in a
  tab of its own, the policy of blobs dropped them and the text lay in
  a heap at the top left, while the picture in the note was right.
- 2026-12-02: §13 names the local profile. It started with no service
  at all, whatever its environment said, so a profile without a server
  behind it could offer no drawing and no transcript. It now reads the
  same settings as the server, from the file its unit loads.
