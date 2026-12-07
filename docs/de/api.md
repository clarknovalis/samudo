# HTTP-API

Jeder Client von samudo, die Web-Oberfläche eingeschlossen, benutzt diese
API und nichts sonst. Die [Kommandozeile](cli.md) deckt sie ganz ab, also
ist `samu <kommando> --format json` der schnellste Weg, eine Antwort zu
sehen. Die Wire-Typen sind das Rust-Crate `samu-api` (nur serde, eigens
versioniert, für crates.io unter dem Namen `samudo-api`); JSON-Beispiele jedes Typs liegen in
[`crates/samu-api/tests/fixtures/`](../../crates/samu-api/tests/fixtures/).

## Konventionen

- IDs sind UUIDv7, Zeitstempel ISO 8601 in UTC mit `Z`, Zeitspannen
  ISO-8601-Dauern (`PT15M`, `P2D`).
- Ein Datum ist `{"date": "2026-11-20"}` (ein ganzer Tag, keine Zone) oder
  `{"at": "2026-11-20T09:00:00+01:00[Europe/Berlin]"}` (ein Zeitpunkt mit
  seiner Zone).
- Felder, die ein Leser nicht kennt, bleiben erhalten; Enum-Werte einer
  neueren Version lesen sich als `unknown` und werden nie zurückgeschrieben.
- Fehler sind ein Statuscode mit
  `{"error": "not_found", "message": "…"}`; Arten sind etwa
  `unauthorized`, `not_found`, `offline` (eine Replik ohne ihren Server).

## Anmelden

```http
POST /login
{"account": "privat", "password": "…", "device": "laptop"}
```

antwortet mit einem Sitzungs-`token` und seinem Ablauf und setzt für
Browser ein Cookie. Das Token als `Authorization: Bearer <token>` senden.
Mit `"kind": "agent"` ist die Sitzung die eines Agenten: Was sie schreibt,
ist als solches markiert. `GET /session` zeigt die Sitzung sowie Zone und
Einstellungen des Kontos; `POST /logout` beendet sie.

Koppeln: `POST /pair/code` (noch einmal mit dem Passwort) macht einen
Einmal-Code für zehn Minuten; `POST /pair` tauscht ihn auf dem neuen Gerät
gegen eine Sitzung.

## Lesen

Jede Route unten, die `scope=<id>` nimmt, nimmt auch `focus=<id>`: einen
Ordner, ein Projekt oder einen Tag, der innerhalb des Scopes weiter
einengt (ADR 0155); `/appointments` nicht. Ein Fokus, der kein Ordner,
Projekt oder Tag des Kontos ist, gibt 404.

| Route | |
|---|---|
| `GET /available` | offene Aufgaben mit Verfügbarkeit, jedem Grund, Zustand und nächstem Zustand; Filter: nur verfügbar, heute, Projekt, alle, Scope, Perspektive, `timebox=<id>` (ihre Aufgaben, auch die ausgeblendeten); eine Aufgabe, die eine geschlossene Timebox ausblendet, kommt trotzdem, mit den Boxen in `hidden_by`; `elsewhere=true` nimmt dazu, was nur ein anderer eigener Scope zeigt, mit diesem Scope als `elsewhere` markiert, nur für einen Hinweis |
| `GET /blocks?perspective=<id>` | was eine Perspektive zeigt, Block für Block: `[{title, icon, block, missing, note, tasks}]`, `tasks` wie bei `/available`, `note` der Text eines Notiz-Blocks (ADR 0146); eine einfache Perspektive ist ein Block, und `/available` antwortet für eine Block-Perspektive mit den Aufgaben aller Blöcke, jede einmal; mit `scope`, und `filter=available|remaining|all` für jeden Block statt seines eigenen (ADR 0116 §9) |
| `GET /available/projects`, `/available/folders` | Projekte (stuck, Review fällig) und Ordner; Projekte nehmen ebenso `elsewhere=true` |
| `GET /reviews` | die Ordner, Tags und Projekte mit fälligem Review, nach Datum, als `{kind, id, review}`; nimmt `scope` und `focus` |
| `GET /forecast` | die Abschnitte des Forecasts, jede Zeile mit dem Grund, warum sie dort steht, und in einem Tag mit `at`: der Uhrzeit, die sie zwischen die Termine stellt |
| `GET /objects/{id}` | ein Objekt beliebiger Art |
| `GET /objects/{id}/logbook` | sein Verlauf |
| `GET /logbook?since=&until=&kind=&device=&limit=` | das Logbuch des Kontos, das Neueste zuerst, jeder Eintrag mit `object_kind` und `title`; ohne Angabe die letzten 7 Tage und 200 Einträge |
| `GET /changes?after=<seq>` | jedes Objekt, das sich nach einer Änderungsnummer geändert hat, für den Cache eines Clients |
| `GET /habits`, `/habits/{id}` | Stand, Serien und Einträge der Gewohnheiten |
| `GET /appointments` | Termine einiger Tage, Wiederholungen aufgefaltet |
| `GET /alarms` | die Erinnerungen an Aufgaben und Termine, die in einem Fenster von höchstens sieben Tagen fällig werden, nach Zeit; `tasks`, `appointments` und `timeboxes` (fehlend jeweils `true`) sagen, welche; das Ende einer Timebox, während eine Uhr auf einer ihrer Aufgaben läuft, trägt `timebox` |
| `GET /clocks/report`, `GET /report` | Zeit und Bericht; `/report` nimmt `parts=done,worked,time,timeboxes` und hat ohne `parts` die `timeboxes` (`[{timebox, planned, clocked, outside}]`, Sekunden), wenn das Konto eine Box hat |
| `GET /timeboxes/occurrences?from=&to=` | wann die Timeboxes an diesen Tagen in der Zone des Kontos offen sind (höchstens ein Jahr): `[{timebox, start, end}]`, nach Beginn; ein Block (eine Timebox mit `start` und `end`) ist ein Vorkommen, und das Vorkommen einer Vorlage, das ein Block mit `template` und `replaces` verschiebt oder auslässt, ist das des Blocks |
| `GET /sun?from=&to=` | die Sonne am `location` des Kontos an diesen Tagen seiner Zone (höchstens ein Jahr): `[{date, dawn, sunrise, sunset, dusk, polar}]`, einer je Tag; bürgerliche Dämmerung, ein Zeitpunkt, den der Tag nicht hat, fehlt, und `polar` (`night`, `midnight_sun`, `white_night`) sagt warum; `[]` ohne Ort |
| `GET /scopes/scheduled` | welchen Scope die Zeitpläne jetzt wählen, und bis wann |
| `GET /blobs/{sha256}` | die Datei hinter einem Anhang |
| `GET /export` | das ganze Konto (siehe [Selbst hosten](self-hosting.md#export-und-wiederherstellung)) |
| `GET /health` | `{"status": "ok", "version": …, "api": …}`, ohne Sitzung |

## Schreiben

Fast jedes Schreiben ist eine Liste von **Änderungen** an `POST /changes`.
Eine Änderung ist eine von:

```json
{"op": "create", "object": "<id>", "kind": "task", "value": {…ganzes Objekt…}, "hlc": …}
{"op": "set",    "object": "<id>", "field": "due", "value": {"date": "2026-11-20"}, "hlc": …}
{"op": "add",    "object": "<id>", "field": "tags", "element": "<tag id>", "position": 0, "hlc": …}
{"op": "remove", "object": "<id>", "field": "tags", "element": "<tag id>", "hlc": …}
{"op": "delete", "object": "<id>", "hlc": …}
```

`set` mit `null` leert ein Feld; eine Property ist das Feld
`properties.<schlüssel>`. `create` ist über die ID idempotent, also macht
ein Client die ID selbst und darf dieselbe Änderung zweimal senden.
Änderungen an Zuständen und am Erledigen dürfen eine `note` fürs Logbuch
tragen.

Die Punkte der Checkliste einer Aufgabe sind Objekte der Art
`checklist_item` (`owner`, `text`, `checked`, `position`), geschrieben mit
den gleichen Änderungen; löscht man eine Aufgabe, gehen ihre Punkte in
derselben Änderung mit (ADR 0141).

`hlc` ist ein Stempel einer hybriden logischen Uhr, `{"wall": <ms>,
"counter": n, "device": "laptop"}`. Der Server entscheidet **je Feld**: Der
spätere Stempel gewinnt. Ein Stempel, der der Uhr des Servers mehr als eine
Stunde vorausgeht, zählt als eine Stunde voraus; so hält ein Gerät mit
falscher Uhr kein Feld gegen spätere Änderungen fest. Das `device` eines
Stempels ist immer das der Sitzung: Was ein Client dort einträgt, wird
ersetzt, und keine Sitzung kann `server` heißen, wie das Gerät der Stempel
des Servers selbst. Jede Änderung bekommt ein Ergebnis:

```json
{"outcome": "applied", "seq": 185}
{"outcome": "superseded", "by": {"wall": …, "counter": 0, "device": "phone"}}
{"outcome": "rejected", "reason": "field \"due\" expects {\"date\"} or {\"at\"}"}
```

Schreiben mit eigener Logik hat eigene Routen:

| Route | |
|---|---|
| `POST /capture` | eine Zeile der [Schnellerfassung](quick-capture.md): Vorschau, anlegen oder auf eine Aufgabe anwenden |
| `POST /capture/lines` | [mehrere Zeilen](quick-capture.md#mehrere-zeilen), je eine Aufgabe, alle oder keine; mit Vorschau |
| `POST /objects/{id}/delete` | löschen, mit dem, was daran hängt |
| `POST /objects/{id}/close` | erledigen oder verwerfen; mit offenen Aufgaben darunter sagt `children` `ask` (nichts schreiben, antworten, wie viele offen sind), `close` oder `lift`; `preview` schreibt nie |
| `PUT /blobs/{sha256}` | eine Datei hochladen; danach einen Anhang anlegen, der sie nennt |
| `POST /attachments/{id}/transcribe` | um das Transkript eines Audio-Anhangs bitten; antwortet sofort mit dem Anhang, `transcript_state` `pending`. Der Text kommt mit den Änderungen, in `transcript`; ein Fehlschlag hinterlässt `failed` und `transcript_error`. 503 auf einem Server ohne [Transkript-Dienst](self-hosting.md#transkripte). Ein Anhang, der mit `transcript_state: "pending"` angelegt wird, bittet um dasselbe |
| `POST /render` | eine Notiz oder ein Kommentar als Dokumentbaum |
| `PUT /calendars/{id}/source`, `POST /calendars/{id}/refresh`, `POST /calendars/discover` | Kalenderquellen; eine Quelle kann Nutzer und Passwort von einem anderen Kalender auf demselben Host übernehmen (`credentials_from`) |
| `POST /calendars/{id}/discover` | die übrigen Kalender auf dem Server eines CalDAV-Kalenders, mit dessen gespeichertem Nutzer und Passwort |
| `POST /calendars/{id}/import` | eine iCalendar-Datei (`text/calendar`) in einen schreibbaren CalDAV-Kalender |
| `POST /appointments/{id}/edit` | einen Termin oder Vorkommen davon ändern |
| `GET`, `POST /hooks` | Webhooks des Kontos |
| `POST /hooks/{name}` | eine signierte Zustellung von außen, ohne Sitzung |

## Live

`GET /events` ist ein Strom von Server-Sent Events. Ein Ereignis
`changed` trägt nur IDs, nie Inhalt:

```json
{"seq": 184, "gone": ["…"], "added": ["…"], "changed": ["…"], "config": false}
```

Ein Client lädt neu, was er zeigt; `config: true` heißt, die Einstellungen
des Kontos haben sich geändert. Ein Ereignis `reset` (`{"seq": 190}`)
heißt: alles, was man zeigt, von Grund auf neu laden.

## Routen der Web-Oberfläche

`/` und `/lib/…` liefern die Web-Oberfläche aus dem Binary; `/o/{id}`
öffnet darin ein Objekt, `/v/{view}` eine Ansicht (siehe
[Web-Oberfläche](web.md#adressen)).
