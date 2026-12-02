<!--
SPDX-FileCopyrightText: 2026 Marc Seibert

SPDX-License-Identifier: AGPL-3.0-or-later
-->

# Handing over as a note

A task sometimes outgrows the task list: its note, comments and
attachments have become material to keep. samudo can hand such a task,
or a whole project, to a **note service**: one HTTP request that carries
the text and every file. What takes it is up to you — a knowledge base,
a wiki, or twenty lines of script that write a folder. samudo knows no
receiver by name; this page is the whole contract
([ADR 0153](adr/0153-handing-over-as-a-note.md)).

Handing over is a copy. The task stays as it is; if the service answers
with a reference to the note, that reference is hung on the task as a
link.

## Setting the service

Each account names its own service: an address, optionally a bearer
token, and whether the note is written as Org (the default) or Markdown.

```sh
samu handover service set https://notes.example.org/handover
echo "$TOKEN" | samu handover service set https://notes.example.org/handover \
    --note-format markdown --token-stdin
samu handover service show
samu handover service remove
```

The token is sealed with the server's `SAMU_SECRET_KEY` and never shown
again. Setting the same address without `--token-stdin` keeps the token;
a new address without one drops it, so a token never goes to an address
it was not given for.

Then, for a task or project:

```sh
samu handover 4f2a91c3          # the task and the open tasks below it
samu handover Gutter --all      # a project, completed tasks too
```

## The request

`POST <address>` with `Authorization: Bearer <token>` (when a token is
set) and a body of `multipart/form-data`. The parts come in this order:

| Part | Content type | Carries |
|---|---|---|
| `meta` | `application/json` | what is handed over, see below |
| `note` | `text/org` or `text/markdown`, UTF-8 | the text |
| `file`, one per attachment | the attachment's media type | its bytes; `filename` is the name the text links it by |

`meta`:

```json
{
  "version": 1,
  "id": "01936f5e-8a00-7c3e-9b1a-000000000004",
  "kind": "task",
  "title": "Plan the trip",
  "source": "samu:01936f5e-8a00-7c3e-9b1a-000000000004",
  "url": "https://samudo.example.org/o/01936f5e-8a00-7c3e-9b1a-000000000004",
  "format": "org",
  "tags": ["travel"],
  "created": "2026-03-01T12:00:00Z",
  "modified": "2026-03-02T08:30:00Z",
  "files": [
    {"name": "ticket.pdf", "media_type": "application/pdf",
     "sha256": "…", "size": 48000}
  ]
}
```

- `kind` is `task` or `project`. `id` stays the same when the same
  object is handed over again: a receiver that keeps it can replace the
  note instead of making a second one. samudo does not remember what it
  handed over.
- `files` lists the `file` parts in their order. Every `name` is unique
  within the request (a second `offer.pdf` is `offer-2.pdf`) and has no
  path separators, control characters or `[ ] < >`.
- Ignore fields you do not know. A change a receiver of version 1 could
  misread will come as version 2.

The text is what `samu show <id> --format org` or `--format md` prints:
the note, the comments in their order with author and time, and the
tasks below with theirs. Each attachment is a relative link to its
`name` — `[[file:ticket.pdf][ticket.pdf]]` in Org,
`[ticket.pdf](ticket.pdf)` or `![…](…)` for a picture in Markdown — so
the note reads right when the files lie beside it. A receiver that
stores them elsewhere or under other names rewrites the links.

## The answer

Any `2xx` means taken. The body may be JSON:

```json
{"ref": "catastr:01936f5e-8a00-7c3e-9b1a-0000000000aa",
 "url": "https://notes.example.org/n/42"}
```

Both fields are optional. `ref` is a URI samudo can open as a
[reference](web.md); without one, an `http(s)` `url` is taken. The
first one given becomes a link on the task, once. Anything but `2xx` is
a failure: samudo reports the status and the start of the body, writes
nothing and does not try again by itself. A redirect is not followed.

## What the server allows

- `https` addresses; plain `http` only to the server's own computer.
- With `SAMU_HANDOVER_HOSTS=notes,notes.example.org` only those hosts,
  and those over `http` too: that is how an operator vouches for a
  service in the same private network.
- `SAMU_HANDOVER_MAX_BYTES` bounds the files of one request. Over it,
  nothing is sent: a note with some of its files missing would look
  complete.
- A demo account has no note service. A restricted session cannot see
  or set it; one with write access can hand over what it sees.
- A request may take two minutes.

On a computer with a local replica the request is passed on to the
server; offline it is refused, not queued.

## A receiver in a few lines

This one writes each hand-over into a folder named by the object's id,
the note as `note.org` or `note.md` and the files beside it. It is an
example of the contract, not something to put on the internet.

```python
#!/usr/bin/env python3
import email, email.policy, json, pathlib
from http.server import BaseHTTPRequestHandler, HTTPServer

ROOT = pathlib.Path("notes")
TOKEN = "change-me"

class Receiver(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.headers.get("Authorization") != f"Bearer {TOKEN}":
            return self.send_error(401)
        body = self.rfile.read(int(self.headers["Content-Length"]))
        head = f"Content-Type: {self.headers['Content-Type']}\r\n\r\n".encode()
        parts = email.message_from_bytes(head + body, policy=email.policy.HTTP)
        meta, folder = None, None
        for part in parts.iter_parts():
            name = part.get_param("name", header="content-disposition")
            data = part.get_payload(decode=True)
            if name == "meta":
                meta = json.loads(data)
                folder = ROOT / meta["id"]
                folder.mkdir(parents=True, exist_ok=True)
            elif name == "note":
                ext = "md" if meta["format"] == "markdown" else "org"
                (folder / f"note.{ext}").write_bytes(data)
            elif name == "file":
                # The names are safe as samudo sends them; a receiver
                # that is reachable by others checks them all the same.
                (folder / pathlib.Path(part.get_filename()).name).write_bytes(data)
        answer = json.dumps({"url": f"http://localhost:8765/{meta['id']}"}).encode()
        self.send_response(201)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(answer)))
        self.end_headers()
        self.wfile.write(answer)

HTTPServer(("127.0.0.1", 8765), Receiver).serve_forever()
```

```sh
echo change-me | samu handover service set http://127.0.0.1:8765/ --token-stdin
```
