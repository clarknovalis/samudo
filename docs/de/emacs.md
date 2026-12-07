# Emacs

`emacs/samu.el` bringt samudo nach Emacs: Ansichten im Stil von
org-agenda, Aktionen am Punkt, ein Puffer je Aufgabe, Schnellerfassung, die
laufende Uhr in der Mode-Line und der Org-Linktyp `samu:`. Alles läuft über
die [Kommandozeile](cli.md) mit `--format json`, also sind Konfiguration,
Sitzung und Server die von `samu`, ein lokales [Profil](profiles.md)
eingeschlossen. Emacs schreibt als die Person, die dort angemeldet ist. Die Oberfläche
in Emacs ist englisch.

## Laden

```elisp
(load "/pfad/zu/samu/emacs/samu.el")
(global-set-key (kbd "C-c s") #'samu)          ; Forecast
(global-set-key (kbd "C-c S") #'samu-capture)  ; Schnellerfassung
(samu-clock-mode-line-mode 1)                  ; laufende Uhr
```

Optionen (`M-x customize-group RET samu`):

| Option | |
|---|---|
| `samu-executable` | die Kommandozeile, vorgegeben `samu` |
| `samu-profile` | wie `--profile`; `nil` = das Standardprofil der Kommandozeile |
| `samu-server`, `samu-account` | wie `--server` / `--account`; `nil` = wie die Kommandozeile |
| `samu-scope` | `nil` = wie die Kommandozeile, `none` = kein Scope, sonst ein Titel; `S` setzt ihn für diese Emacs-Sitzung |
| `samu-focus` | `nil` = wie die Kommandozeile, `none` = kein Fokus, sonst die ID eines Ordners, Projekts oder Tags; `C-x n n` und `C-x n w` setzen ihn |
| `samu-link-target` | `emacs` (Vorgabe) oder `browser`; `C-u` beim Folgen nimmt das andere |
| `samu-web-url` | die Web-Oberfläche, für den Browser und den Export |
| `samu-capture-link` | Erfassen aus einer Datei vermerkt die Stelle |
| `samu-live` | offene Puffer und die Uhr folgen Änderungen (vorgegeben an); `samu-toggle-live` |
| `samu-clock-interval` | Sekunden zwischen zwei Aktualisierungen der Uhr |

`samu-switch-profile` und `samu-switch-account` wechseln Profil oder Konto
für diese Emacs-Sitzung.

## Ansichten

| Kommando | |
|---|---|
| `samu`, `samu-forecast` | Forecast: überfällig, heute, markiert, die nächsten Tage, später |
| `samu-inbox` | Aufgaben ohne Projekt |
| `samu-available` | verfügbar, nach Projekt |
| `samu-today` | geplant für heute oder früher |
| `samu-flagged` | markiert |
| `samu-project` | ein Projekt |
| `samu-tag` | ein Tag mit allem darunter |
| `samu-search` | Wörter in Titel, Notiz, ID |
| `samu-projects` | alle Projekte; `RET` öffnet eins |
| `samu-review` | Ordner, Tags und Projekte mit fälligem Review, die ältesten zuerst |
| `samu-show` | eine Aufgabe in einem eigenen Puffer |
| `samu-habit-show` | eine Gewohnheit: Serie, Quote, die letzten 12 Wochen, die Einträge |
| `samu-clock-report` | die erfasste Zeit |

Unter Evil starten die Puffer im Emacs-State.

## Tasten

Die Tasten sind die der [Web-Oberfläche](web.md#tasten), die Navigation
die von Emacs. Mit `M` markierte Aufgaben nehmen
`x f m t s X DEL , : C-c C-s C-c C-d e` gemeinsam.

| Taste | |
|---|---|
| `n` `p`, `j` `k` | nächste / vorige Aufgabe |
| `RET` / `TAB` | Aufgabe zeigen / im anderen Fenster |
| `x` | erledigen / wieder öffnen; mit offenen Aufgaben darunter fragt es: `t` mit erledigen, `l` herausholen, `c` abbrechen |
| `s` / `t` | nächster Zustand / Zustand per Taste |
| `f` | Markierung an/aus |
| `c`, `I` / `O` | Uhr umschalten; ein / aus |
| `m`, `C-c C-w` | verschieben: Inbox oder Projekt, mit `C-u` unter eine Aufgabe |
| `e` | mit Zeichen bearbeiten: `@tag #projekt !A d:fr ~30m every:1w // notiz /vorlage z:30m` |
| `,` | Priorität A/B/C, Leertaste: keine |
| `:` | Tags; fehlende werden angelegt |
| `C-c C-s` / `C-c C-d` | geplant / fällig mit `org-read-date`, eine getippte Uhrzeit bleibt (`+1 14:30`), `C-u` leert |
| `a` / `A` | erfassen / als Unteraufgabe |
| `C` | mit Vorlage erfassen: danach die Taste der Vorlage, wie in org-capture |
| `/` | suchen |
| `X` / `DEL` | verwerfen / löschen, beide fragen vorher; verwerfen fragt nach offenen Aufgaben darunter wie `x` |
| `w` | den `samu:`-Link kopieren |
| `M` `u` `U` `B` | markieren, Markierung weg, alle weg, Aktion auf die markierten |
| `S` | Scope |
| `C-x n n`, `C-x n w` | auf Ordner, Projekt oder Tag einengen (Fokus); aufheben |
| `R` | Projekt, Ordner oder Tag als geprüft markieren |
| `h` | eine [Gewohnheit](#gewohnheiten), gefolgt von einer Taste |
| `g` `q` `?` | neu laden, beenden, Hilfe |

Im Puffer einer Aufgabe außerdem:

| Taste | |
|---|---|
| `T` | Titel |
| `N` | Notiz bearbeiten (Org oder Markdown); `C-c C-c` speichert, `C-c C-k` verwirft |
| `C` | einen Kommentar schreiben, ebenso |
| `+` | eine Datei anhängen |
| `RET` | auf einem Kind: es zeigen; auf einem Anhang: ihn öffnen; auf einer Property: `samu open` |
| `o` | eine Property öffnen |
| `l` | Logbuch zeigen/verbergen |

Aktionstasten wirken auf die Unteraufgabe am Punkt, sonst auf die Aufgabe
des Puffers.

## Gewohnheiten

Eine Zeile einer [Gewohnheit](habits.md) zeigt vor dem Titel, wie es um
den laufenden Zeitraum steht: ✓, sobald das Ziel erreicht ist, ✗ für heute
nicht getan, ‖ für eine Pause, ○ für noch nicht. Mit einer Einheit oder
einem Ziel über eins folgt die Menge, etwa `5/8 Glas` oder `2/3 week`, und
dann die Serie, etwa `🔥4` (`samu-habit-streak-mark`). Eine Gewohnheit zum
Vermeiden zeigt `free for n d`. Die Zahlen kommen aus `samu habit list`,
einmal bei jedem Füllen eines Puffers, durch denselben Scope wie die
Ansicht.

| Taste | |
|---|---|
| `h h`, `h d` | heute getan: +1. `C-u 3 h h` trägt 3 ein, `C-u h h` fragt nach einem früheren Tag |
| `h f` | heute nicht getan; bei einer Gewohnheit zum Vermeiden ein Rückfall. `C-u` fragt nach dem Tag |
| `h p` | Pause von einem Tag bis zu einem Tag; die Serie reißt nicht |
| `h u` | den zuletzt gemachten Eintrag löschen, nach Rückfrage |
| `h s` | der Puffer der Gewohnheit |

Eintragen erledigt die Gewohnheit nie; das tut `x`, und es beendet sie.
Mit markierten Aufgaben tragen `h h`, `h f` und `h p` für jede davon ein.

Der Aufgabenpuffer einer Gewohnheit zeigt ihr Ziel, heute, die Serie und
die Quoten. Der Puffer der Gewohnheit (`h s`, `samu-habit-show`) zeigt
dazu die letzten 12 Wochen als Kalender, `#` getan, `+` teilweise, `x`
nicht getan, `=` Pause, `.` nichts, und die Einträge dieser Zeit. `DEL`
auf einem Eintrag löscht ihn, `RET` öffnet die Aufgabe, `g` lädt neu.

## Erfassen

`samu-capture` liest eine Zeile der [Schnellerfassung](quick-capture.md).
`TAB` ergänzt `#projekt`, `@tag` und `/vorlage`. Eine aktive Region wird
die Notiz. Aus einer Datei heraus kommt ein Org-Link auf die Zeile dazu
(`samu-capture-link`). `samu-capture-lines` macht aus jeder Zeile der
Region eine Aufgabe, eine eingerückte Zeile unter der darüber
([mehrere Zeilen](quick-capture.md#mehrere-zeilen)); ohne Region öffnet es
einen Puffer für die Zeilen, `C-c C-c` legt sie an, `C-c C-k` verwirft.
Mehrere Zeilen, die man in `samu-capture` einfügt, gehen denselben Weg.

`samu-capture-template` (in den Ansichten `C`, sonst `C-u C-u a`) arbeitet
wie `org-capture`: Ein kleines Fenster listet die Vorlagen mit ihren
Tasten, eine Taste wählt eine, und die Zeile beginnt mit ihrem `/name`.
Eine Taste setzt man mit `samu template key <name> <taste>` oder unter
„Vorlagen“ in den Einstellungen des Webs.

## Org-Links

`samu:<id>` ist ein Org-Linktyp, sobald `ol` geladen ist.

- **Folgen** öffnet eine Aufgabe oder ein Projekt in einem Aufgabenpuffer,
  einen Tag oder Ordner als Ansicht; mit `samu-link-target` = `browser`
  oder `C-u` in der Web-Oberfläche.
- **`org-store-link`** in einem samu-Puffer speichert die Aufgabe am Punkt
  mit ihrem Titel.
- **`C-c C-l samu: RET`** ergänzt über die offenen Aufgaben.
- **Export** ergibt `<samu-web-url>/o/<id>`.

## Live

Solange ein samu-Puffer offen ist oder die Uhr in der Mode-Line steht,
läuft ein Prozess `samu events`. Jede Änderung, auch aus dem Web, der App
oder der Kommandozeile, frischt die sichtbaren Puffer und die Uhr auf, nach
einer Sekunde Ruhe und nicht, während der Minibuffer liest. Punkt,
Markierungen und die erste Zeile jedes Fensters bleiben, wo sie waren.
Endet der Prozess, verbindet er sich nach 5 Sekunden neu, dann mit
verdoppelten Pausen bis zu einer Minute.

Emacs wartet nie darauf, dass sich ein Puffer füllt. Die Kommandozeile
wird im Hintergrund gefragt, mehrere Aufrufe nebeneinander, und der Puffer
behält, was er zeigt, bis die Antworten da sind; solange steht ` …` in der
Mode-Line, und ein neuer Puffer zeigt `Loading …`. Ein Puffer in keinem
Fenster wird gar nicht aufgefrischt: er füllt sich, sobald man zu ihm
zurückwechselt. Nur eine Taste, die etwas ändert, wartet auf ihren einen
Aufruf, damit ihr Fehler sofort zu sehen ist. Der Puffer einer Aufgabe
füllt sich aus einem einzigen Aufruf, `samu show --full`.

## Aus einer Org-Überschrift

`M-x samu-org-capture-heading` auf einer Überschrift einer Org-Datei
macht daraus eine Aufgabe, im Eingang:

| In Org | In samudo |
|---|---|
| die Überschrift, ohne Schlüsselwort, Priorität und Tags | Titel |
| der Text darunter, bis zur nächsten Überschrift | Notiz |
| `SCHEDULED` | geplant, als Tag oder Tag mit Uhrzeit |
| `DEADLINE` | fällig, als Tag oder Tag mit Uhrzeit |
| Tags | die Tags dieses Namens, die es gibt; die übrigen nennt der Echo-Bereich, angelegt wird keiner |

Der `samu:`-Link der Aufgabe steht danach in der Property `SAMU` der
Überschrift. Auf einer Überschrift, die sie hat, öffnet das Kommando die
Aufgabe, statt eine zweite anzulegen. Die Überschrift bleibt, wie sie
ist, und nichts fließt zurück: von da an lebt die Aufgabe in samudo.
Wiederholung und Priorität werden nicht übernommen.

## In der Org-Agenda

`samu-org-agenda` zeigt die Aufgaben von samudo in der Org-Agenda, nur
lesend. Dies kommt unter eine Überschrift einer Datei in
`org-agenda-files`:

```org
* samudo
%%(samu-org-agenda)
```

Jeder Tag führt dann, was an ihm fällig, geplant oder ab ihm verfügbar
ist, und heute zusätzlich das Überfällige, jeweils als `samu:`-Link, der
die Aufgabe öffnet. Die Tage kommen aus dem Forecast, wie der Server ihn
berechnet, durch `samu-scope`. Termine aus Kalendern und Aufgaben, die nur
markiert sind, bleiben weg. Geschrieben wird nichts: Erledigen, Daten und
das Übrige bleiben bei den Tasten der samu-Puffer.

Der Forecast wird höchstens einmal in der Minute gefragt, und neu nach
einer Änderung; die Agenda einer Woche ist ein Aufruf. Ohne Netz bleibt
die Agenda leer und sagt das einmal.

## Aus eigenem Elisp

Ein Name mit einem Strich ist für den Gebrauch von außen gedacht und
bleibt; einer mit zweien (`samu--…`) kann sich mit jeder Version ändern.
Die Funktionen warten auf die Kommandozeile und signalisieren
`samu-error`, wenn sie scheitert.

| Funktion | Liefert |
|---|---|
| `(samu-tasks ARGS…)` | die Zeilen von `samu list` mit diesen Argumenten, durch den Scope: `(samu-tasks "--available")` |
| `(samu-forecast-rows)` | die Zeilen des Forecasts in der Reihenfolge jedes Tages, jede mit `section`, `date`, `title`, `why`, und `at` bei einer Aufgabe, die an einer Uhrzeit steht |
| `(samu-task ID)` | eine Aufgabe oder ein Projekt, wie `samu show` es ausgibt, oder nil |
| `(samu-add TEXT :parent ID :note NOTIZ :literal t)` | erfasst eine Zeile der Schnellerfassung und gibt den Datensatz zurück; mit `:literal` ist der Text der Titel, Wort für Wort, und `:parent` wird abgelehnt |
| `(samu-id-at-point)` | die ID der Aufgabe in dieser Zeile eines samu-Puffers |
| `(samu-get OBJEKT SCHLÜSSEL…)` | ein Wert in dem, was die anderen liefern: `(samu-get row 'status 'task 'due)` |

Drei Hooks:

- `samu-after-action-hook` läuft, nachdem ein Kommando in Emacs etwas
  geschrieben hat.
- `samu-after-refresh-hook` läuft in einem samu-Puffer jedes Mal, wenn er
  neu gefüllt wurde, auch wenn die Änderung von woanders kam.
- `samu-after-capture-functions` wird mit dem Datensatz jeder Aufgabe
  aufgerufen, die in Emacs erfasst wurde.

```elisp
(add-hook 'samu-after-capture-functions
          (lambda (record)
            (kill-new (concat "samu:" (samu-get record 'id)))))
```
