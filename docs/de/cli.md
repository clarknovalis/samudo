# Kommandozeile

`samu` spricht mit dem Server über seine API und deckt sie ganz ab: Jede
Route hat ein Kommando. Andere Clients bauen darauf auf: [Emacs](emacs.md)
und das [Desktop-Widget](desktop-widget.md) rufen `samu` mit
`--format json` auf.

`samu help` und `samu <kommando> --help` listen alles; diese Seite zeigt
die Kommandos nach Aufgabe. IDs lassen sich ganz angeben, mit ihren
letzten acht Zeichen, wie `samu list` sie ausgibt, oder mit ihrem Anfang.
Was in derselben Minute entstand, hat denselben Anfang; dann nennt das
Kommando die passenden IDs und verlangt eine längere.

## Einrichten

```sh
make install                               # samu nach ~/.local/bin
vim ~/.config/samu/config.toml
```

```toml
server = "https://samu.example.org"
account = "privat"
device = "laptop"               # der Name dieses Geräts; ohne: der Hostname
web = "https://samu.example.org" # wo samu:-Links öffnen; ohne: der Server

# Was den Wert einer Property auf diesem Gerät öffnet: argv, keine Shell
[open]
jira = ["mein-jira-skript", "{value}"]
```

```sh
samu login                        # fragt nach dem Passwort
samu session                      # wer und wo
samu health                       # antwortet der Server?
```

Mehrere Konten auf einem Rechner sind [Profile](profiles.md) in derselben
Datei; `--profile <name>` oder `SAMU_PROFILE` wählt eins.

### Optionen und Umgebung

| Option | Umgebung | |
|---|---|---|
| `--server` | `SAMU_SERVER` | die Adresse des Servers |
| `--account` | `SAMU_ACCOUNT` | das Konto |
| `--profile` | `SAMU_PROFILE` | ein Profil der Konfigurationsdatei |
| | `SAMU_DEVICE` | der Gerätename |
| | `SAMU_CONFIG` | die Konfigurationsdatei (vorgegeben `~/.config/samu/config.toml`) |
| | `SAMU_STATE` | wo Sitzungs-Tokens liegen (vorgegeben `~/.local/state/samu`) |
| | `SAMU_WEB` | die Web-Oberfläche für `samu:`-Links |
| `--format` | | `plain` (Vorgabe), `json`, `jsonl`, `tsv`; für `samu list` auch `md`, `org` |

Daten gehen nach stdout, Meldungen nach stderr.

### Exit-Codes

| Code | Bedeutet |
|---|---|
| 0 | erledigt |
| 1 | etwas anderes ging schief |
| 2 | falscher Aufruf oder ein Profil, das fehlt oder kaputt ist |
| 3 | nicht gefunden (auch: `samu clock out` ohne laufende Uhr) |
| 4 | der Server war nicht erreichbar |
| 6 | nicht angemeldet, oder die Anmeldung schlug fehl |
| 7 | `samu done`/`drop` (auch `bulk`): unter einer Aufgabe ist noch etwas offen, und `--children` sagt nicht, was damit geschieht; nichts wurde geändert |

### Ein Handy koppeln

```sh
samu pair phone          # fragt nach dem Passwort, gibt einen Code und einen QR-Code aus
```

Der Code gilt einmal, für zehn Minuten. In der Android-App scannen oder auf
einem anderen Rechner mit `samu login --code <code>` benutzen.

### Agenten

Ein KI-Assistent oder ein Skript sollte eine eigene Sitzung haben, damit
das, was er schreibt, als das eines Agenten markiert ist:

```sh
SAMU_STATE=~/.local/state/samu-agent SAMU_DEVICE=assistant samu login --agent
```

Eine solche Sitzung lässt sich auf einige Ordner und Projekte mit allem
darunter beschränken; sie sieht dann nichts anderes, nicht einmal die
Inbox. Benannt werden sie mit dem Pfad, wie `samu folder list` ihn zeigt,
ein Projekt auch mit seinem Titel, oder mit der ID. Eine beschränkte
Sitzung meldet sich direkt beim Server an, nicht über die lokale Replik.

```sh
samu login --agent --only arbeit/ki                  # dort lesen und schreiben
samu login --agent --only arbeit/ki --read-only      # nur lesen
samu session                                         # zeigt die Freigabe
```

`samu sessions` listet die Sitzungen des Kontos (nie ihre Tokens), und
`samu session end <id>` beendet eine, aus der Sitzung eines Menschen für
das ganze Konto.

Auf einem Server, der Registrierungen annimmt
([Selbst hosten](self-hosting.md#registrierung)):

```sh
samu register --info                               # was der Server erlaubt
samu register                                      # ein Demo-Konto; Name und Passwort einmal ausgegeben
samu register alice --password-stdin --demo de     # ein eigenes Konto
samu demo de                                       # Demo-Inhalt ins angemeldete Konto
samu account delete                                # ein registriertes Konto, endgültig
```

## Erfassen

```sh
samu add "Fliesenleger anrufen #Bad @telefon d:fr ~15m"
samu add "Milch kaufen" --dry-run         # zeigen, nichts schreiben
samu add --literal "#hashtag im Titel"    # der Text als Titel, wörtlich
samu add "Teilschritt" --parent 4f2a91c3
samu add "Log lesen" --note - < log.txt   # die Notiz von stdin
samu add "Entwurf /woche"                 # mit einer Vorlage
samu add --lines - < liste.txt            # eine Aufgabe je Zeile, eingerückte darunter
```

Die Zeichen stehen unter [Schnellerfassung](quick-capture.md). Vorlagen:
`samu template list | add | text | remind | key | rename | delete`; die
Erinnerung einer Vorlage ist `planned`, `due:1h`, `defer:30m` oder
`daily@20:00`.

## Nachsehen

```sh
samu list                      # offene Aufgaben mit ihrer Verfügbarkeit
samu list --available --tag telefon
samu list --today              # geplant für heute oder früher
samu list --flagged
samu list --inbox              # Aufgaben ohne Projekt
samu list --project Bad --all
samu list --search fliesen     # Wörter in Titel, Notiz oder ID, keine Chips
samu list --query "#Bad ist:markiert fliesen"   # die ganze Suchsprache
samu list --perspective "Kurze Anrufe"
samu list --columns state,due,estimate,worked,prop:jira   # als Tabelle
samu list --quadrants          # jede Aufgabe mit ihrem Quadranten der Matrix
samu projects                  # Projekte mit ihrer Verfügbarkeit
samu projects --stuck          # aktiv, ohne verfügbare Aufgabe
samu projects --review         # Review fällig
samu reviews                   # Ordner, Tags und Projekte mit fälligem Review
samu forecast                  # überfällig, heute, markiert, nächste Tage, später
samu show 4f2a91c3             # ein Objekt, alle Felder
samu show 4f2a91c3 --full      # Aufgabe oder Projekt mit allem, was ihre
                               # Ansicht zeigt: Zeile, Aufgaben darunter,
                               # Kommentare, Dateien, Erinnerungen, Properties,
                               # Habit; --log nimmt das Logbuch dazu
samu log 4f2a91c3              # sein Logbuch
samu logbook --since 1h --kind deleted,moved   # das des Kontos
samu prop 4f2a91c3             # seine Properties, auch geerbte
samu blockers 4f2a91c3         # die Aufgaben, auf die es wartet
```

Der gewählte [Scope](concepts.md#scopes) gilt; `--scope <name>` wählt
einen anderen, `--no-scope` keinen. Ohne Scope fehlt, was einen eigenen
Scope hat; diesen Scope wählen, um es zu sehen.

`--columns` gibt eine Tabelle aus, mit denselben Spaltennamen wie die
Web-Oberfläche (`worked` ist die Zeit auf den Uhren, `remaining` Schätzung
minus Ist; eine Aktionsgruppe zählt ihren Teilbaum); ohne Wert die
Vorgabe-Spalten, eine Tabellen-Perspektive bringt ihre eigenen mit.

`--quadrants` nennt zu jeder Aufgabe den Quadranten der
[Eisenhower-Matrix](concepts.md#eisenhower-matrix): `do`, `schedule`,
`delegate`, `drop` oder `unsorted`, nach den Einstellungen des Kontos;
mit `--format json` als Feld `quadrant`. Eine Perspektive, die eine
Matrix ist oder nach Quadrant gruppiert, zeigt ihn von selbst, mit ihren
eigenen Einstellungen.

`--format md` gibt die Aufgaben als Markdown-Aufgabenliste aus,
`--format org` als Org-Überschriften, so wie `samu export-org` eine
Aufgabe schreibt; eine Unteraufgabe, deren Elternaufgabe mit aufgelistet
ist, steht darunter. Beide nehmen jeden Filter von `samu list` und sind
das, was der Export der Web-Oberfläche schreibt:

```sh
samu list --perspective "Diese Woche" --format org > woche.org
samu list --project Garten --all --format md
```

`--full` hängt an jede Aufgabe ihre Notiz, Kommentare und Anhänge.
`samu show <id> --format md|org` schreibt eine Aufgabe mit allem darunter
oder ein Projekt mit seinen Aufgaben in derselben ausführlichen Form;
`--all` nimmt die erledigten und verworfenen dazu:

```sh
samu show 4f2a91c3 --format md
samu list --project Garten --format org --full > garten.org
```

Jedes andere Kommando, `--bare` und eine Block-Perspektive lehnen sie ab
(Exit-Code 2).

Eine Block-Perspektive bekommt vor jedem Block eine Überschrift
(`▸ Titel (n)`), in tsv die Überschrift als erste Spalte, in json die
Blöcke mit ihren Aufgaben. Jedes Argument von `samu perspective blocks`
ist ein Block: `:today`, `:inbox` oder `:flagged`, `:note #Projekt` oder
`:note <id>` für die Notiz eines Projekts oder einer Aufgabe, der Name
einer einfachen Perspektive, sonst eine eigene Suche des Blocks;
` | Überschrift` gibt ihm eine Überschrift. Ein Notiz-Block druckt seine
Überschrift ohne Zahl und die Notiz, wie sie geschrieben ist, eingerückt;
in json steht sie als `note`, in tsv hat er keine Zeile. `--available`,
`--remaining` oder `--all` gelten für diesen Aufruf in jedem Block statt
seines eigenen Filters; `--remaining` wird sonst abgelehnt, dort ist es
die Vorgabe.

## Ändern

```sh
samu edit 4f2a91c3 "@besorgung !A d:mo // nach dem Preis fragen"
samu set 4f2a91c3 title "Fliesenleger nochmal anrufen"
samu set 4f2a91c3 flagged true          # Werte sind JSON, sonst ein String
samu set 4f2a91c3 properties.jira ABC-1
samu unset 4f2a91c3 due
samu done 4f2a91c3
samu drop 4f2a91c3 --note "nicht mehr nötig"
samu done 7c01e2b4 --children close     # eine Gruppe: ihre offenen Aufgaben miterledigen
samu done 7c01e2b4 --children lift      # oder eine Ebene höher holen
samu state 4f2a91c3 Wartet             # ein Zustand seines Ablaufs, per Titel oder Taste
samu state 4f2a91c3 --next
samu block 4f2a91c3 9e01d2aa            # warten, bis 9e01d2aa erledigt ist
samu unblock 4f2a91c3 9e01d2aa
samu remind 4f2a91c3 --before 1d        # einen Tag vor fällig
samu remind 4f2a91c3 --at 2026-11-20T08:30
samu remind 4f2a91c3 --daily 20:00      # jeden Tag; eine Gewohnheit nur, solange offen
samu reminders
samu delete 4f2a91c3 --dry-run          # zählen, was ginge
```

`samu done` und `samu drop` auf einer Aufgabe, unter der noch etwas offen
ist, ändern nichts und enden mit 7; sie zählen die offenen auf.
`--children close` schließt sie mit, `--children lift` holt die offenen
direkten Kinder eine Ebene höher, direkt hinter die Aufgabe. `samu bulk
done` fragt so nur nach offenen Aufgaben, die nicht selbst ausgewählt sind.

`samu delete` auf einem Projekt verschiebt seine Aufgaben in die Inbox;
`--tasks delete` löscht sie mit, `--tasks <projekt>` verschiebt sie dorthin.

### Checklisten

```sh
samu checklist add 4f2a91c3 "Milch"         # ein Punkt
printf -- '- [ ] Brot\n- [x] Butter\n' | samu checklist add 4f2a91c3 -
samu checklist list 4f2a91c3                # Platz, Marke, Text
samu checklist check 5b7e01d4               # ein Punkt, nach seiner ID
samu checklist uncheck 5b7e01d4
samu checklist edit 5b7e01d4 "Hafermilch"
samu checklist move 5b7e01d4 1              # an Platz 1
samu checklist rm 5b7e01d4
samu checklist to-subtask 5b7e01d4          # der Punkt wird Unteraufgabe
samu checklist from-subtask 9e01d2aa        # eine schlichte Unteraufgabe wird Punkt
samu checklist to-subtasks 4f2a91c3         # die ganze Liste
samu checklist from-subtasks 4f2a91c3       # jede schlichte Unteraufgabe
```

`add` liest einen Punkt je Zeile, aus dem Argument oder mit `-` von
stdin; die Marker einer Org- oder Markdown-Liste fallen weg, `[x]` hakt
den Punkt ab. `from-subtask` lehnt eine Unteraufgabe mit Notiz, Daten,
Tags und Ähnlichem ab und nennt den Grund; `from-subtasks` wandelt die
schlichten um und nennt die übrigen auf stderr. `samu show --full` trägt
die Liste.

### Viele auf einmal

```sh
samu list --tag telefon --format tsv | samu bulk done -
samu bulk move --to Bad 4f2a91c3 9e01d2aa
samu bulk date due morgen -            # IDs von stdin
```

`samu bulk` nimmt `done`, `drop`, `reopen`, `flag`, `unflag`, `move`,
`tag`, `state`, `date` und `delete`. `samu bulk date` setzt `defer`, `due`
oder `planned` mit den Datumswörtern der Schnellerfassung, wahlweise mit
einer Uhrzeit dahinter in der Zone des Kontos: `fr`, `2026-11-25`,
`"morgen 14:30"`; `none` löscht es. Ohne Uhrzeit bleibt es ein ganzer Tag.

### Orte und Tags

```sh
samu folder add Zuhause
samu project add Bad --folder Zuhause
samu project from-task 4f2a91c3        # eine Aufgabe mit ihren Kindern wird ein Projekt
samu tag add Ort/Büro                  # Büro unter Ort
samu tag add Status --exclusive --default-workflow  # ein Ablauf; seine Kinder sind Zustände
samu tag add Status/Wartet --key w     # --ask-note verlangt beim Betreten eine Notiz
samu tag set Status/Wartet --status on-hold --ask-note true
samu tag set Entwicklung --exclusive true --default-workflow true
samu tag list
samu review Bad                        # als geprüft markieren: Projekt, Ordner oder Tag
samu set 2b850a11 review_interval P1M  # auch ein Ordner oder Tag, per ID, kommt monatlich
```

`rename`, `move` und `delete` wirken auf Ordner, Projekte und Tags, wie
`--help` zeigt.

`samu tag set` ändert einen Tag nachträglich: `--exclusive` macht ihn
zum Ablauf oder nimmt das zurück (abgelehnt, solange ein Projekt ihn
nutzt), `--default-workflow` macht ihn zum Ablauf der Projekte, die
keinen nennen (der bisherige ist es dann nicht mehr), `--status
active|on-hold|dropped`, und bei einem Zustand `--key` (`none` nimmt
sie weg) und `--ask-note`. Ein Ablauf und seine Zustände haben dieselben
Felder; darum sagt das Kommando auf stderr, was es geändert hat.

`samu project from-task` macht aus einer Aufgabe ein Projekt: Das Projekt
übernimmt Titel, Notiz, Daten, Markierung und Tags, die direkten Kinder
werden seine obersten Aufgaben. Die Aufgabe selbst bleibt, mit
Kommentaren, Clocks, Links und Properties, als letzte Aufgabe im Projekt,
ihr Titel mit `Notizen: ` davor (`--prefix`, oder `--keep-title`). Eine
Aufgabe mit der Property `source` behält ihren Titel, den schreibt ein
Abgleich. `--folder` wählt den Ordner, sonst der des Projekts der Aufgabe;
`--dry-run` schreibt nichts.

## Kommentare und Dateien

```sh
samu comment 4f2a91c3 "Angerufen, meldet sich Montag"
echo "längerer Text" | samu comment 4f2a91c3 -
samu comments 4f2a91c3
samu attach 4f2a91c3 foto.jpg
samu attachments 4f2a91c3
samu blob get <sha256> > datei
samu attach 4f2a91c3 memo.m4a --transcribe
samu transcribe 9c1d77e0
samu attach 9c1d77e0 plan.excalidraw.svg --replace
```

`--transcribe` bittet zusammen mit dem Anhang um das Transkript einer
Audiodatei; `samu transcribe` für einen Anhang, der schon da ist, über
dessen ID. Beides braucht einen Server mit
[Transkript-Dienst](self-hosting.md#transkripte). Der Text entsteht im
Hintergrund und steht in `samu attachments` (`transcript`,
`transcript_state`).

`--replace` legt die Datei unter einen vorhandenen Anhang, statt einen
neuen anzulegen; die ID ist dann die des Anhangs. Nur eine
[Zeichnung](self-hosting.md#zeichnungen) (ein Name auf `.excalidraw.svg`
oder `.drawio.svg`) bekommt eine neue Datei; jeder andere Anhang behält
seine. `samu session --format json` nennt die Editoren des Servers als
`draw_editor`, für Skizzen, und `diagram_editor`, für Diagramme.

Kommentare sind Org oder Markdown; `samu render` zeigt, wie ein Text
gelesen wird.

## Zeit

```sh
samu clock in 4f2a91c3
samu clock status
samu clock out
samu clock add 4f2a91c3 "gestern 2h"
samu clock list 4f2a91c3
samu clock set 7c01 --start 2026-11-09T08:30 --note "Telefonat"
samu report --days 7 --by project
samu report --q "#Bad" --part time
samu report --days 7 --part timeboxes   # je Box: geplant, geclockt, außerhalb
```

`clock set` ändert Beginn, Ende oder Notiz einer Clock; `--running`
lässt eine beendete wieder laufen. Im Web: im Inspektor unter „Zeit“
auf die Clock klicken.

`samu clock in` sagt auf stderr, wann eine geschlossene
[Timebox](concepts.md#timeboxes) der Aufgabe als Nächstes aufgeht. Ohne
`--part` enthält der Bericht die Timeboxes, wenn es welche gibt.

Der Bericht zählt die eigene Arbeit; `--q "autor:agent"` zeigt die der
Agenten, `autor:alle` die aller (englisch `author:agent`, `author:all`
geht ebenso).

## Kalender

```sh
samu calendar discover https://dav.example.org --username alice --password-stdin --add
samu calendar add Feiertage --url https://example.org/feiertage.ics
samu calendar discover --from Privat --add Arbeit      # weitere Kalender auf demselben Server
samu calendar import Privat export.ics
samu calendar list
samu calendar refresh <id>
samu appointments --from 2026-11-16 --to 2026-11-22
samu appointment add Zahnarzt --start 2026-11-20T10:00 --end 2026-11-20T11:00 --calendar Privat
```

`--from` übernimmt Nutzer und Passwort von einem schon vorhandenen
CalDAV-Kalender; sie bleiben auf dem Server. `samu calendar import`
schickt jeden Termin der Datei unverändert an den Server des Kalenders,
ersetzt einen mit derselben UID und meldet auf stderr, was ausgelassen
wurde oder scheiterte (Exit 1, wenn etwas scheiterte). Kalender abzurufen
braucht einen geheimen Schlüssel auf dem Server (siehe
[Selbst hosten](self-hosting.md#der-geheime-schlüssel)).

```sh
samu alarms                                  # Erinnerungen der nächsten 24 Stunden
samu alarms --to 2026-11-22 --no-tasks       # nur Termine, bis zu diesem Tag
samu alarms --no-timeboxes                   # ohne die Enden von Timeboxes
```

## Scopes, Perspektiven, Einstellungen

```sh
samu scope add --only Arbeit Arbeit    # nur, was der Ordner Arbeit abdeckt; --except für den Rest
samu scope use Arbeit                  # auf diesem Gerät
samu scope use auto                    # den Zeitplänen der Scopes folgen
samu scope use --none
samu focus Garten                      # jede Ansicht hier auf Ordner, Projekt oder Tag eingeengt
samu focus                             # zeigt den Fokus
samu list --no-focus                   # einmal daran vorbei; --focus tag:telefon für einen anderen
samu focus --widen
samu scope schedule Arbeit "mo-fr 08:00-17:00"
samu timebox add Vibecoding --window "mo-fr 17:00-19:00" --color teal --hide @vibecoding
samu timebox set Vibecoding --window "mo-fr 17:00-19:00" --window "sa 10:00-12:00" --hide off
samu timebox set Vibecoding --search "@vibecoding #Prototyp"   # die ganze Suche
samu timebox list                      # die Vorlagen; --blocks nimmt die Blöcke dazu
samu timebox add Briefe --at "2026-12-09 08:00-09:30"   # ein Block an einem Tag, ohne Regel
samu timebox set <block-id> --at "2026-12-09 10:00-11:00"
samu timebox move Vibecoding 2026-12-08 --at "2026-12-08 19:00-21:00"   # nur an diesem Tag
samu timebox skip Vibecoding 2026-12-10   # den Platzhalter löschen bringt es zurück
samu timebox occurrences --from 2026-12-07 --to 2026-12-13
samu list --timebox Vibecoding         # ihre Aufgaben, auch während sie sie ausblendet
samu timebox delete Vibecoding
samu set <id> own_scope Arbeit         # ein Ordner, Projekt oder Tag nur in Arbeit
samu unset <id> own_scope              # wieder überall
samu perspective add "Kurze Anrufe" '@telefon ~<15m'
samu perspective view "Kurze Anrufe" table --columns state,due,estimate,worked
samu perspective add Einordnen --matrix '#Bad'   # erscheint als Eisenhower-Matrix
samu perspective view "Kurze Anrufe" matrix      # list, board, table oder matrix
samu perspective arrange "Kurze Anrufe" --group quadrant
samu perspective matrix Einordnen                # ihre eigenen Matrix-Einstellungen; leer heißt: die des Kontos
samu perspective matrix Einordnen --important A --urgent-tag heute --flag on
samu perspective matrix Einordnen --flag account # diese eine wieder wie im Konto; --clear alle drei
samu perspective add Morgen --blocks :today "Kurze Anrufe | Am Schreibtisch" "@büro ist:wartet" :flagged
samu perspective blocks Morgen                   # zeigt die Blöcke, je eine Zeile; --clear macht sie einfach
samu perspective detach Morgen 2                 # Block 2 wird eine Kopie der Suche seiner Perspektive
samu perspective extract Morgen 3 Wartet         # die Suche von Block 3 wird die Perspektive Wartet
samu perspective dedupe Morgen off               # eine Aufgabe in jedem Block, der sie zeigt
samu settings                          # die Einstellungen des Kontos
samu settings set remind-time 08:00
samu settings set due-soon P3D
samu settings set matrix-important A   # A oder B: ab welcher Priorität eine Aufgabe wichtig ist
samu settings set matrix-urgent-tag heute   # ein Tag per Name oder Pfad, oder none
samu settings set matrix-flag on       # eine markierte Aufgabe ist dringend
samu settings set location 52.52,13.40   # Breite,Länge für den Sonnenstand; none entfernt ihn
samu sun --from 2026-12-21 --to 2026-12-27   # Dämmerung, Auf- und Untergang je Tag
```

`samu list` lässt weg, was eine geschlossene Timebox ausblendet, und sagt
auf stderr, wie viele davon fällig sind; mit `--search`, `--query` oder
`--timebox` zeigt es sie mit.

## Gewohnheiten

`samu habit` legt [Gewohnheiten](habits.md) an, trägt sie ein und zeigt sie.

## Live und roh

```sh
samu events                    # eine Zeile je Änderung, wenn sie geschieht
samu changes --after 0         # was sich nach einer Änderungsnummer geändert hat
samu apply changes.json        # rohe Änderungen senden; siehe API
```

## Import und Export

```sh
samu import org ~/org --dry-run        # die offenen Aufgaben eines Org-Agenda-Verzeichnisses
samu import org ~/org
samu export ~/samu-export --org        # das Konto als JSON-Dateien, und samu.org
samu export-org ~/samu-export          # samu.org neu, nur aus dem Verzeichnis
```

Der Import kann wieder laufen: Was ein früherer Lauf hereingebracht hat,
bleibt, wie es ist. Der Export ist unter
[Selbst hosten](self-hosting.md#export-und-wiederherstellung) beschrieben.

## Hooks

`samu hook add | list | secret | remove | send` verwalten Webhooks, an die
ein Absender von außen liefert; siehe [Erfassen vom Index-Ring](ring.md).

## Links öffnen

`samu open <id> <schlüssel>` öffnet den Wert einer Property mit dem
Kommando dieses Geräts aus `[open]`, sonst mit `xdg-open`.
`samu open-uri` nimmt `samu:<id>`- und `samu-open:`-Adressen aus dem
Browser; `make install` meldet es an.

## zsh-Vervollständigung

```sh
source <(COMPLETE=zsh samu)      # in ~/.zshrc, nach compinit
```

Sie ergänzt Kommandos, Optionen, Aufgaben-IDs mit Titeln, Zustände und in
`samu add` die `@tags`, `#projekte`, Daten, Schätzungen und
Wiederholungen, live vom Server.
