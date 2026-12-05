# Uhren

samudo läuft auf keiner Uhr und enthält keine Bibliothek eines
Herstellers. Stattdessen beantwortet die Android-App anderen Apps auf
demselben Handy einen kleinen Vertrag: drei Lesezugriffe und einen
Schreibzugriff, je ein JSON-Text hinein und einer heraus. Eine Uhr wird
von einem **Adapter** bedient: einer eigenen App, die auf der einen Seite
diesen Vertrag spricht und auf der anderen den Kanal ihres Herstellers
(Connect IQ, die Datenschicht von Wear OS, Pebbles Begleit-App). Wer eine
weitere Uhr will, schreibt einen Adapter und eine Uhren-App und ändert
nichts an samudo. Diese Seite ist der ganze Vertrag, Version 1
([ADR 0154](../adr/0154-watches.md), englisch).

Die Uhr rechnet nichts und spricht nie mit dem Server. Sie zeigt Listen,
die das Handy vorbereitet hat, und schickt Aktionen; das Handy wendet eine
Aktion an, als wäre sie in der App getippt worden, und synct sie als
seine eigene. Eine Uhr ist kein Gerät des Kontos und hält kein Token.

## In der App

*Einstellungen → Uhren* hat zwei Teile.

- **Ansichten auf der Uhr:** welche von Heute, Inbox, Habits und den
  einfachen Perspektiven eine Uhr zeigt, und in welcher Reihenfolge. Die
  Auswahl gilt für alle Uhren des Handys. Die Ansichten folgen dem Scope,
  der auf dem Handy gewählt ist, wie die Listen der App; die Habits
  beachten ihn nicht.
- **Adapter:** Ein Adapter erscheint hier, sobald er die App anspricht,
  mit Name, Paket und dem SHA-256 seiner Signatur. Bis du ihn
  **erlaubst**, liest und schreibt er nichts. Ein **abgewiesener** Adapter
  bleibt in der Liste, damit er nicht erneut anfragt; **Vergessen**
  entfernt ihn. Die Erlaubnis liegt auf dem Handy und endet, wenn der
  Adapter mit einem anderen Schlüssel signiert ist.
- **Notizen zeigen**, an einem erlaubten Adapter: Er darf dann auch die
  Notiz und die Kommentare einer Aufgabe lesen. Der Schalter ist aus, bis
  du ihn einschaltest, und wieder aus, nachdem dem Adapter die Erlaubnis
  entzogen wurde. In einer Notiz kann stehen, was der Titel nur andeutet,
  und damit verlässt sie das Handy in Richtung Uhr.

Ein erlaubter Adapter liest die gewählten Ansichten und schreibt die
unten genannten Aktionen, sonst nichts; Notizen und Kommentare nur mit
*Notizen zeigen*.

## Der Kanal

Die App exportiert einen Content-Provider unter
`content://<App-ID>.watch`, für die veröffentlichte App also
`content://de.samudo.app.watch`. `index`, `view`, `task` und `apply`
sind seine `call`-Methoden:

- die Anfrage ist das `arg` des Aufrufs, ein JSON-Text; `index` nimmt
  keins;
- die Antwort ist der Text unter dem Schlüssel `json` im Bundle, das
  zurückkommt;
- jede andere Methode antwortet `null`. Das tut auch `task` in einer
  App aus der Zeit davor; eine solche App schickt auch keine `steps`
  (siehe unten).

```kotlin
val samudo = Uri.parse("content://de.samudo.app.watch")

fun ask(method: String, request: JSONObject? = null): JSONObject? =
    contentResolver.call(samudo, method, request?.toString(), null)
        ?.getString("json")
        ?.let(::JSONObject)

val index = ask("index")
val today = ask("view", JSONObject().put("version", 1).put("id", "today").put("limit", 8))
```

Der Provider verlangt keine Berechtigung. Ab Android 11 muss ein Adapter
die App sehen können, um sie zu erreichen; sein Manifest nennt darum den
Provider:

```xml
<queries>
    <provider android:authorities="de.samudo.app.watch" />
</queries>
```

Nach einem Sync oder einer Änderung, die die Antwort von `index`
verändert, benachrichtigt die App die Adresse des Providers. Ein Adapter
kann dort einen `ContentObserver` anmelden und selbst entscheiden, wann er
die Uhr weckt. Die Nachricht sagt nur, dass sich etwas geändert hat.

## `index`: was die Uhr zeigen kann

```json
{
  "version": 1,
  "versions": [1],
  "views": [
    {"id": "today", "kind": "today", "title": "Heute", "count": 5},
    {"id": "inbox", "kind": "inbox", "title": "Eingang", "count": 3},
    {"id": "habits", "kind": "habits", "title": "Habits", "count": 4},
    {"id": "01920000-0000-7000-8000-000000000001", "kind": "perspective",
     "title": "Warten", "count": 2}
  ],
  "clock": {"task": "01920000-0000-7000-8000-000000000002",
            "title": "Beleg scannen", "started": "2026-12-03T08:59:00Z"},
  "templates": [{"id": "01920000-0000-7000-8000-000000000003", "title": "Anruf"}]
}
```

- `views` sind die in den Einstellungen gewählten Ansichten in ihrer
  Reihenfolge. `id` ist das, wonach `view` gefragt wird; `kind` (`today`,
  `inbox`, `habits`, `perspective`) ist für das Symbol; `count` ist die
  Zahl der Zeilen jetzt.
- `clock` ist die laufende Uhr und fehlt, wenn keine läuft. Die Sekunden
  zählt die Uhr ab `started` selbst.
- `templates` sind die Erfassungsvorlagen, mit einem Druck abzulegen; das
  Feld fehlt, wenn es keine gibt.
- `versions` nennt jede Version des Vertrags, die die App beantwortet.

## `view`: die Zeilen einer Ansicht

Die Anfrage:

```json
{"version": 1, "id": "today", "limit": 8, "after": "01920000-0000-7000-8000-000000000005"}
```

- `limit` wählt die Uhr: 20, wenn es fehlt, höchstens 50, mindestens 1.
- `after` ist das `next` der Seite davor und fehlt bei der ersten Seite.

Die Antwort:

```json
{
  "version": 1,
  "id": "today",
  "rows": [
    {"id": "01920000-0000-7000-8000-000000000002", "title": "Beleg scannen",
     "line": "fällig 14:00", "mark": "soon"},
    {"id": "01920000-0000-7000-8000-000000000004", "title": "Wasser",
     "line": "5/8 Gläser · Serie 12",
     "habit": {"button": "amount", "met": false, "amount": 5, "target": 8,
               "unit": "Glas", "presets": [1, 2, 3, 5, 10], "streak": 12}}
  ],
  "next": "01920000-0000-7000-8000-000000000004"
}
```

- `title` und `line` sind fertiger Text zum Zeichnen, in der Sprache der
  App auf dem Handy. Die Uhr formatiert kein Datum und entscheidet nicht,
  was verfügbar ist. `line` kann fehlen.
- `mark` ist `soon`, `overdue` oder `flagged` und fehlt bei einer Zeile,
  an der nichts auffällt.
- `habit` steht bei einem Habit. `button` sagt, was ein Druck tut: `done`
  (einmal in der Periode, ein Haken), `count` (eins mehr), `amount` (eine
  Menge aus `presets`, in `unit`) oder `relapse` (ein Habit zum
  Vermeiden). `met` sagt, ob das Ziel der Periode erreicht ist, `amount`
  und `target`, wie weit es ist.
- `steps` steht bei einer Aufgabe mit Checkliste oder Unteraufgaben:
  `{"done": 2, "total": 4}` zählt die Punkte ihrer Checkliste und die
  Unteraufgaben direkt unter ihr zusammen. `task` beantwortet sie.
- `next` fehlt auf der letzten Seite. Hat die Zeile, die ein `after`
  nennt, die Ansicht inzwischen verlassen, ist die Antwort der Fehler
  `unknown_after`, und die Uhr lädt die Ansicht von vorn.

## `task`: die Schritte einer Aufgabe

Die Anfrage nennt eine Zeile einer Ansicht oder einen Schritt, der eine
Unteraufgabe ist:

```json
{"version": 1, "id": "01920000-0000-7000-8000-000000000002"}
```

Die Antwort:

```json
{
  "version": 1,
  "id": "01920000-0000-7000-8000-000000000002",
  "title": "Shop for the weekend",
  "line": "due 14:00",
  "mark": "soon",
  "steps": [
    {"id": "01920000-0000-7000-8000-000000000021", "kind": "item", "title": "Milk", "done": true},
    {"id": "01920000-0000-7000-8000-000000000022", "kind": "item", "title": "Bread"},
    {"id": "01920000-0000-7000-8000-000000000023", "kind": "task", "title": "Fetch the drinks",
     "steps": {"done": 1, "total": 3}},
    {"id": "01920000-0000-7000-8000-000000000024", "kind": "task", "title": "Return the bottles",
     "done": true}
  ]
}
```

- `steps` sind die Punkte der Checkliste in ihrer Reihenfolge, dann die
  Unteraufgaben direkt unter der Aufgabe in ihrer; es fehlt, wenn sie
  keines von beiden hat. `done` fehlt bei einem offenen Schritt.
- Ein Schritt der Art `item` wird mit der Aktion `check` abgehakt und
  wieder geöffnet. Einer der Art `task` wird mit `complete` erledigt, und
  er ist eine Aufgabe, nach der `task` gefragt werden kann: seine eigenen
  `steps` sagen, wie weit er ist.
- `title`, `line` und `mark` sind die ihrer Zeile. Eine Unteraufgabe,
  die keine Ansicht für sich zeigt, hat weder `line` noch `mark`.
- Eine Aufgabe, die in keiner gewählten Ansicht steht und unter keiner
  ihrer Aufgaben, wird mit dem Fehler `unknown_task` beantwortet.

Einem Adapter mit eingeschaltetem *Notizen zeigen* nennt die Antwort
auch die Notiz der Aufgabe und ihre Kommentare:

```json
{
  "version": 1,
  "id": "01920000-0000-7000-8000-000000000002",
  "title": "Shop for the weekend",
  "note": {"text": "The market closes at **14:00**. …", "more": true},
  "comments": [
    {"id": "01920000-0000-7000-8000-000000000032", "line": "phone · 3 Dec 09:41",
     "text": "They were out of oat milk, try the other shop."},
    {"id": "01920000-0000-7000-8000-000000000031", "line": "laptop · 2 Dec 18:05",
     "text": "A long comment that was cut where", "more": true}
  ]
}
```

- `note.text` ist die Notiz, wie sie geschrieben wurde, samt ihrer
  Auszeichnung, höchstens 2000 Zeichen. `more` steht da, wenn gekürzt
  wurde; der Rest wird auf dem Handy gelesen. `note` fehlt, wenn die
  Aufgabe keine hat.
- `comments` sind die neuesten zehn, der neueste zuerst, jeder bei 500
  Zeichen gekürzt, ebenfalls mit `more`. `line` sagt, wer ihn wann
  geschrieben hat, fertig zum Zeichnen: der Name des Geräts, der Tag,
  wenn es nicht heute ist, die Uhrzeit in der Zone des Kontos. Ein
  Kommentar, der noch auf dem Handy wartet, nennt kein Gerät.
- Eine Zeile von `view` trägt `notes`, wenn ihre Aufgabe eine Notiz oder
  Kommentare hat: `{"note": true, "comments": 3}`; `note` fehlt, wenn es
  keine gibt, `comments` bei null. Gezählt werden alle Kommentare, nicht
  nur die zehn, die `task` nennt.
- Ohne *Notizen zeigen* fehlen `note`, `comments` und `notes`, wie bei
  einer Aufgabe, die nichts davon hat. Einen Fehler gibt es dafür nicht.
- Nur lesend: keine Aktion schreibt eine Notiz oder einen Kommentar.

## `apply`: Aktionen

Die Anfrage trägt beliebig viele Aktionen:

```json
{"version": 1, "actions": [
  {"id": "a1", "at": "2026-12-03T09:41:07Z", "kind": "complete",
   "task": "01920000-0000-7000-8000-000000000002"},
  {"id": "a2", "at": "2026-12-03T09:41:30Z", "kind": "clock_in",
   "task": "01920000-0000-7000-8000-000000000006"},
  {"id": "a3", "at": "2026-12-03T10:23:45Z", "kind": "clock_out"},
  {"id": "a4", "at": "2026-12-03T10:24:00Z", "kind": "habit",
   "task": "01920000-0000-7000-8000-000000000004",
   "entry": "done", "amount": 2, "day": "2026-12-03"},
  {"id": "a5", "at": "2026-12-03T10:30:00Z", "kind": "capture", "text": "Milch kaufen morgen"},
  {"id": "a6", "at": "2026-12-03T10:31:00Z", "kind": "capture",
   "template": "01920000-0000-7000-8000-000000000003"}
]}
```

| `kind` | Felder | Wirkung |
|---|---|---|
| `complete` | `task` | erledigt eine offene Aufgabe; eine Uhr, die auf ihr läuft, hält an |
| `clock_in` | `task` | startet eine Uhr auf einer Aufgabe oder einem Projekt; eine, die woanders läuft, endet |
| `clock_out` | | hält die laufende Uhr an |
| `habit` | `task`, `entry`, wahlweise `amount` und `day` | ein Eintrag eines Habits: `entry` ist `done`, `fail` (bei einem Habit zum Vermeiden ein Rückfall) oder `pause`; `amount` nur bei `done`, 1, wenn es fehlt; `day` ist der Tag, für den er zählt, ohne Angabe der Tag von `at` |
| `check` | `item`, `checked` | hakt einen Punkt einer Checkliste ab oder öffnet ihn wieder |
| `capture` | `text` oder `template`, oder beides | eine neue Aufgabe: `text` geht durch die [Schnellerfassung](quick-capture.md) wie getippter Text; ein `template` ohne Text legt die Zeile der Vorlage mit der Uhrzeit von `at` ab, zum Vervollständigen am Handy |

- `id` ist ein beliebiger Text, den die Uhr sich ausdenkt, eindeutig je
  Adapter. Die App merkt sich die angewandten IDs sieben Tage lang, je
  Adapter; eine doppelt zugestellte Aktion wird also einmal angewandt.
- `at` ist die Zeit der Uhr, zu der die Aktion eingegeben wurde, und sie
  ist Inhalt: Beginn und Ende einer Uhr, das Erledigen einer Aufgabe, das
  Anlegen einer erfassten. Ein `at` bis zu zwei Minuten vor der Zeit des
  Handys gilt als die Zeit des Handys, denn zwei Uhren stimmen nie auf die
  Sekunde überein. Eines, das weiter voraus liegt oder älter ist als
  sieben Tage, wird abgelehnt.
- Aktionen werden in der gegebenen Reihenfolge angewandt. Eine abgelehnte
  hält die übrigen nicht auf.

Die Antwort hat ein Ergebnis je Aktion, in deren Reihenfolge:

```json
{"version": 1, "outcomes": [
  {"id": "a1", "status": "applied"},
  {"id": "a2", "status": "duplicate"},
  {"id": "a3", "status": "refused", "reason": "no clock is running"}
]}
```

`applied`, `duplicate` (schon angewandt, unter derselben ID) und `refused`
sind alle endgültig: Die Uhr verwirft die Aktion nach jedem davon, keines
verlangt einen weiteren Versuch. `reason` ist englischer Text für ein
Protokoll.

Es gibt keine Aktion zum Zurücknehmen. Eine Uhr, die „Rückgängig“
anbietet, hält die Aktion ein paar Sekunden zurück, bevor sie sie
schickt. Sprache ist Text, wenn sie ankommt: Eine Uhr mit Mikrofon macht
sie mit eigenen Mitteln zu Text und schickt ein `capture`.

## Fehler

Ein Aufruf, der sich nicht wie gefragt beantworten lässt, bekommt
stattdessen dies:

```json
{"version": 1, "error": {"code": "unknown_view",
                         "reason": "no view 01920000-0000-7000-8000-000000000001"}}
```

| `code` | Bedeutung |
|---|---|
| `not_allowed` | der Adapter ist in den Einstellungen der App nicht erlaubt; dem Nutzer sagen, dass er ihn unter *Einstellungen → Uhren* erlaubt |
| `unknown_view` | keine Ansicht mit dieser `id` ist für die Uhr gewählt; `index` neu lesen |
| `unknown_after` | die Zeile, die `after` nennt, hat die Ansicht verlassen; die Ansicht von vorn laden |
| `unknown_task` | keine gewählte Ansicht zeigt diese Aufgabe oder eine über ihr; die Ansicht neu laden |
| `unsupported_version` | die App beantwortet diese `version` nicht |
| `bad_request` | die Anfrage ist kein JSON der erwarteten Form |
| `failed` | die App konnte nicht antworten; später noch einmal versuchen |

`reason` ist englischer Text für ein Protokoll, nicht für das Zifferblatt.
Ein `apply` bekommt nur dann einen Fehler, wenn der ganze Aufruf nicht zu
lesen ist; eine Aktion, die sich nicht anwenden lässt, ist in ihrem
Ergebnis `refused`.

## Versionen und unbekannte Werte

- Felder, die du nicht kennst, ignorieren.
- Einen Wert, den du nicht kennst, als den schlichtesten zeichnen: ein
  unbekanntes `mark` wie keines, ein unbekanntes `kind` einer Ansicht ohne
  Symbol, einen unbekannten `button` als keinen Knopf, ein unbekanntes
  `kind` eines Schritts als Zeile, die nichts abhakt. Ein unbekannter
  `status` ist endgültig wie die anderen.
- Eine Änderung, die ein Adapter der Version 1 falsch lesen könnte, kommt
  als Version 2. Die App beantwortet weiter jede Version, die in
  `versions` steht.

## Typen

Die Rust-Typen jedes Textes auf dieser Seite stehen in der Crate
`samudo-api`, Modul `watch`, die unter MIT oder Apache-2.0 benutzt werden
darf; ein Adapter kann also die Lizenz tragen, die die Bibliothek seines
Herstellers verlangt. Ein JSON-Beispiel je Typ liegt unter
[`crates/samu-api/tests/fixtures/`](https://github.com/clarknovalis/samudo/tree/main/crates/samu-api/tests/fixtures)
(`watch_*`).

## Ohne Uhr ausprobieren

Der Vertrag lässt sich nicht an einem Rechner ausprobieren; ein Adapter
wird gegen die App auf einem Handy oder einem Emulator entwickelt. Die
Shell von adb ist ein Aufrufer wie jeder andere und muss darum einmal
erlaubt werden: `index` aufrufen, dann „Shell“ unter *Einstellungen →
Uhren* erlauben.

```sh
adb shell content call --uri content://de.samudo.app.watch --method index
adb shell content call --uri content://de.samudo.app.watch --method view \
    --arg "'{\"version\":1,\"id\":\"today\",\"limit\":3}'"
adb shell content call --uri content://de.samudo.app.watch --method apply \
    --arg "'{\"version\":1,\"actions\":[{\"id\":\"t1\",\"at\":\"2026-12-03T10:30:00Z\",\"kind\":\"capture\",\"text\":\"Milch kaufen\"}]}'"
```

Für `at` die jetzige Zeit nehmen; „Shell“ danach wieder entziehen.

## Was eine Uhr außer Reichweite tut

Eine Uhr außer Reichweite ihres Handys zeigt, was sie zuletzt bekommen
hat, und was auf ihr eingegeben wird, wartet auf der Uhr, bis der Adapter
es zustellen kann. Wie viel sie behält, ist Sache der Uhren-App: Der
Vertrag blättert, damit eine Uhr mit wenig Speicher eine Ansicht nach der
anderen halten kann.
