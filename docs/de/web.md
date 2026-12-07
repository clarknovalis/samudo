# Web-Oberfläche

Der Server liefert die Web-Oberfläche unter `/` aus. Sie braucht sonst
nichts: keinen Build-Schritt, nichts von fremden Seiten. Anmelden mit
Konto und Passwort; die Sitzung ist ein Cookie. Die Oberfläche spricht
Deutsch oder Englisch, gewählt je Browser (siehe [Sprache](#sprache)).

Nimmt der Server [Registrierungen](self-hosting.md#registrierung) an,
hat die Anmeldeseite dazu „Konto anlegen“: Name, Passwort und die Sprache
des Demo-Inhalts („keine“, wo der Server es erlaubt). Auf einem
Demo-Server legt „Ausprobieren“ ein Demo-Konto an, ohne etwas zu fragen,
und zeigt Name und Passwort einmal; ein Banner sagt danach, an welchem Tag
das Konto gelöscht wird, wenn es bis dahin nicht benutzt wird.

## Aufbau

Links die Seitenleiste: eine Leiste der Ansichten und daneben die Spalte
der offenen Ansicht; in der Mitte die Liste; rechts die Details der
gewählten Aufgabe. Unter 800 px Breite liegt die Leiste unten, der Rest
stapelt sich, und die Aufgabe ersetzt die Liste („‹ Liste“ geht zurück).

### Obere Leiste

- **Suche** (`/`): freier Text und Chips, siehe [Suchsprache](search.md).
- **Sprachnotiz** („● Sprachnotiz“, `r`): nimmt Ton auf; nochmal drücken
  legt eine Inbox-Aufgabe „Sprachnotiz *Datum Uhrzeit*“ mit der Aufnahme
  als Anhang an; Escape verwirft. Auf einem Server mit
  [Transkript-Dienst](self-hosting.md#transkripte) wird das Gesprochene
  danach zum Titel (die erste Zeile) und zur Notiz, wenn du beides
  inzwischen nicht geändert hast.
- **Erfassen** („+ Erfassen“, `n`): das Fenster der
  [Schnellerfassung](quick-capture.md). Beim Tippen erscheint die Vorschau
  des Servers als Chips und Warnungen; in `#…` und `@…` schlägt es bekannte
  Projekte und Tags vor (↑ ↓, Tab oder Enter nimmt einen). Enter legt die
  Aufgabe an; Tab legt sie an und öffnet sie in den Details. `C` und eine
  Taste erfasst mit einer Vorlage. Fügt man
  [mehrere Zeilen](quick-capture.md#mehrere-zeilen) ein, drückt
  Umschalt+Enter oder den Schalter „Mehrere Zeilen“, wird das Fenster
  mehrzeilig und zeigt jede Aufgabe in der Vorschau; Enter legt alle an,
  Umschalt+Enter beginnt eine neue Zeile. „mehrere Zeilen erfassen“ kann
  eine eigene Taste bekommen.
- **Scope**-Auswahl: der [Scope](concepts.md#scopes) dieses Browsers. Ein
  Scope mit Farbe tönt die Linie zwischen Seitenleiste und Liste, solange
  er gewählt ist. Daneben zählt ein Hinweis die fälligen Aufgaben, die
  nicht zu sehen sind: die außerhalb des Scopes und die, die eine
  geschlossene [Timebox](concepts.md#timeboxes) ausblendet; sein Tooltip
  sagt, welche.
- **Fokus**: Solange ein [Fokus](concepts.md#fokus) gesetzt ist, steht
  unter dem Logo ein blauer Abschnitt „Fokus: …“; sein Name öffnet Ordner,
  Projekt oder Tag, ✕ hebt ihn auf. Eine Leiste ohne Titel zeigt nur 🎯,
  das ihn aufhebt. `F` wählt einen Fokus unter allen Ordnern, Projekten und
  Tags, „Fokussieren“ im Menü eines Ordners oder Projekts der Seitenleiste
  setzt ihn dort, `W` hebt ihn auf. Die Ordner über dem Fokus bleiben grau
  in der Seitenleiste stehen, als sein Pfad.

### Seitenleiste

Die Seitenleiste hat zwei Spalten ([ADR 0159](../adr/0159-a-bar-and-a-pane-per-view.md)).
Die **Leiste** hält die Ansichten (Inbox, Projekte, Tags, Heute, Forecast,
Kalender, Markiert, Stuck, Review, Bericht, Perspektiven) und die
Perspektiven, die man dorthin geholt hat, jede mit ihrer Zahl, unten das
Kontomenü. Die **Spalte** daneben zeigt, was zur offenen Ansicht passt:

| Spalte | zeigt | für |
|---|---|---|
| Projekte | Ordner und Projekte, mit Statusfilter (verbleibend, aktiv, ruht, erledigt, verworfen, alle) | Projekte, Stuck, Perspektiven nach Projekt oder Ordner gruppiert |
| Tags | den Tag-Baum, nur Tags mit Aufgaben, die die Liste zeigt; neben „Tags“ alle Tags | Tags, Heute, Markiert, übrige Perspektiven, Block-Perspektiven |
| Tage | überfällig, heute, die nächsten Tage, später | Forecast |
| Kalender | einen kleinen Monat zum Springen und die Kalender mit je einem Schalter | Kalender |
| Review | was zum Review fällig ist, nach Art | Review |
| Perspektiven | alle Perspektiven, mit ihrem Menü und „+“ | Perspektiven |

**Tags** (`g a`) listet die offenen Aufgaben mit einem Tag, nach Tag
gruppiert; seine Spalte ist der ganze Tag-Baum, in dem Tags angelegt
(„+“), umbenannt, unter einen anderen gezogen und zugeklappt werden.
Inbox und Bericht haben keine Spalte. In der Projekte-Spalte von
„Projekte“ öffnet ein Klick das Projekt; in jeder anderen Spalte
**schränkt ein Klick die Liste ein** auf das Gewählte (ein Projekt oder
Ordner, ein Tag samt seinen Unter-Tags, ein Datum in Forecast, ein
Objekt zum Review), Strg-Klick (Cmd auf dem Mac) wählt mehrere, ein Klick auf das
Gewählte oder Escape hebt es auf. Eine andere Ansicht beginnt ohne Wahl.

Aufgaben aus der Liste, auf ein Projekt gezogen, wandern dorthin, auf
einen Tag bekommen sie ihn, auf ein Datum werden sie dafür geplant. In
der Leiste nimmt Inbox sie aus ihrem Projekt, Markiert markiert sie,
Heute plant sie für heute.

Ein zweiter Klick auf die offene Ansicht klappt ihre Spalte weg, ein
dritter holt sie zurück; das bleibt je Ansicht im Browser. Unter 800 px
öffnet ein Tipp auf die offene Ansicht ihre Spalte als Seite über der
Liste, und eine Wahl schließt sie wieder.

Das **Kontomenü** nennt, wer angemeldet ist; eine
[beschränkte Sitzung](cli.md#agenten) zeigt dazu ihre Freigabe
(„Freigabe: tec/ai · lesen und schreiben“). Es hat „Konto“ (seine
Einstellungen), die Darstellung (System, Hell, Dunkel), die
[Sprache](#sprache) (System, Deutsch, English), „Handy koppeln“ und
„Abmelden“. Die Sitzung einer Person über das ganze Konto hat dazu
„Sitzungen“: jede Sitzung des Kontos mit Gerät, Art, Freigabe und den
Tagen, an denen sie begann und abläuft; „Beenden“ beendet eine. Die
eigene endet mit „Abmelden“.

`[` schaltet die Seitenleiste durch Leiste mit Spalte, nur Leiste (nur
Symbole) und weg. Einstellungen → Seitenleiste hat „Titel in der Leiste
zeigen“; ohne sie steht die Leiste als Symbole neben der Spalte. Ordner
und Projekte werden in der Projekte-Spalte angelegt, umbenannt,
verschoben und zugeklappt.

Der Inspektor lässt sich schließen, seine Spalte bekommt dann die Mitte:
`i` schließt und öffnet ihn. Solange er zu ist, wählt ein Klick auf eine
Zeile die Aufgabe nur aus; Enter, „Öffnen“ im Menü oder ein Klick auf
einen Block im Kalender holen den Inspektor für diese Aufgabe, und Escape
nimmt ihn wieder weg. Doppelklick und `]` öffnen die Aufgabe wie bisher
über die ganze Breite. Der Knopf mit den drei Spalten in der Kopfzeile
(`w`) stellt beide Seiten auf einmal: *Alles*, *Ohne Inspektor*, *Ohne
Leiste*, *Nur Mitte*; eine Leiste allein bleibt allein. Die Wahl bleibt
im Browser, je Art der Ansicht, damit der Kalender ohne Inspektor stehen
kann und die Listen mit ihm: Listen und Tabellen, das Board, die Matrix,
der Kalender und der Bericht haben je ihre eigene
([ADR 0151](../adr/0151-window-layouts.md)). Unter 800 px lässt sich der
Inspektor nicht schließen.

Ansichten und Perspektiven oben lassen sich **anordnen**
([ADR 0142](../adr/0142-arranging-the-sidebar.md)). Das Menü einer
Perspektive hat „Zu den Ansichten“, das sie zwischen die Ansichten
stellt, und „Zurück zu den Perspektiven“; dort lassen sich die Einträge
in jede Reihenfolge ziehen. Jeder Eintrag außer Inbox hat „In der
Leiste ausblenden“. Einstellungen → Leiste zeigt alle mit Griff und
Schalter, dazu „Alle wieder zeigen“. Eine ausgeblendete Ansicht öffnet
weiter über ihre Taste und die Palette, eine ausgeblendete Perspektive
wirkt weiter als Block einer Block-Perspektive. Ein angepasstes „Heute“
ist so eine Block-Perspektive an der Stelle von „Heute“, mit „Heute“
ausgeblendet. Die Anordnung gilt nur in diesem Browser.

„+“ in der Spalte Perspektiven legt eine Perspektive oder eine
[Block-Perspektive](concepts.md#perspektiven) an; „Blöcke …“ im Menü
einer Block-Perspektive listet ihre Blöcke: Perspektiven, die Ansichten
Inbox, Heute und Markiert, eine eigene Suche oder die Notiz eines
Projekts hinzufügen, einem eine
eigene Überschrift geben, per Ziehen oder ↑ ↓ ordnen, entfernen, und
„Doppelte nur einmal“ schalten. Eine eigene Suche wird in ihrer Zeile
bearbeitet: die Suche, der Filter, Gruppieren, Sortieren und Liste oder
Tabelle. „Lösen“ macht aus einem Block, der auf eine Perspektive
verweist, eine Kopie ihrer Suche; „Als Perspektive sichern …“ macht aus
einer Suche eine Perspektive, auf die der Block dann verweist. „Als
Text“ zeigt die Blöcke als Zeilen, eine je Block, wie unter
[Perspektiven](concepts.md#perspektiven) beschrieben, mit einer Vorschau,
was aus jeder Zeile wird und wie viele Aufgaben sie zeigt; eine Zeile,
die kein Block ist, wird markiert, und der Dialog sichert erst, wenn sie
stimmt.

Über einer Block-Perspektive steht im Filter „Je Block“: jeder Block
zeigt, was sein eigener Filter durchlässt. „Verfügbar“, „Verbleibend“
oder „Alle“ gelten dort für alle Blöcke zugleich, auch die Ansichten
Inbox, Heute und Markiert, bis du die Perspektive verlässt; gespeichert
wird nichts.

In der Liste ist jeder Block ein Abschnitt zum Zuklappen; ein leerer
ist gedimmt und bei jedem Öffnen der Perspektive zugeklappt. Seine
Überschrift öffnet die Perspektive oder Ansicht des Blocks, und seine
Zeilen sind angeordnet wie in dieser Perspektive, als Liste oder Tabelle
(ein Board oder eine Matrix erscheint als Liste). Eine eigene Suche ist so angeordnet,
wie sie es sagt, und „⋯“ in ihrer Überschrift sichert sie als
Perspektive. Das Suchfeld sucht dort über alles. Eine Suche in der
Suchleiste kommt mit „Als Block in …“ direkt in eine Block-Perspektive
oder in eine neue. Ein Notiz-Block zeigt die Notiz gerendert; seine
Überschrift öffnet das Projekt oder die Aufgabe, eine Checkbox wird
gleich dort abgehakt, und der Stift oder ein Doppelklick bearbeitet die
Notiz an Ort und Stelle.

### Liste

- Ein Schalter für **Verfügbar / Verbleibend / Alle**.
- **Anordnen**: gruppieren nach Projekt, Ordner, Tag, Zustand, Priorität,
  Datum, [Quadrant](concepts.md#eisenhower-matrix) oder gar nicht; sortieren nach eigener Reihenfolge, fällig,
  geplant, Start, Titel, angelegt, geändert, Schätzung oder Priorität, mit
  einem zweiten Schlüssel; bleibt je Ansicht in diesem Browser.
- Jede Zeile zeigt die Priorität als Balken, vor dem Titel einen gelben
  Zettel, wenn die Aufgabe eine Notiz hat, den Titel, die Markierung und
  🚧 für einen Blocker. **Zeile …**
  bestimmt den Rest, in diesem Browser für alle Listen. Es zeigt Zeile 1
  mit dem Titel, Zeile 2 und „Aus“ als Reihen von Feldern (Fällig,
  Zustand, Tags, Ort, Grund, Start, Geplant, Schätzung, Wiederholung,
  die erste Zeile der Notiz, erstellt, geändert): ein Feld an seine
  Stelle ziehen, oder mit ← → in seiner Reihe und ↑ ↓ in die Reihe
  darüber oder darunter verschieben. Ein Feld vor dem Titel steht vor
  ihm, eins dahinter neben ihm, eins in Zeile 2 darunter. Ab Werk steht
  der Zustand vor dem Titel, Fällig dahinter, Tags, Ort und Grund
  darunter. Beide Zeilen bleiben einzeilig; was hinten steht, fällt
  zuerst weg, Felder vor dem Titel nie. „Kurzform mit Symbolen“
  schreibt `▶ Mo 10.11.` für Start, `◷` für Geplant, `~1h30` für die
  Schätzung, `↻2w` für eine Wiederholung und Tags als Chips.
- **Board** („Liste | Board“): dieselben Aufgaben als Karten in Spalten.
  Die Spalten sind die Zustände eines Ablaufs oder eine geordnete Liste von
  Tags, dazu „Ohne“ und „Erledigt“ (die letzten 7 Tage), jede mit einem
  optionalen WIP-Limit. Eine Karte ziehen setzt den Zustand, tauscht den
  Tag, erledigt oder öffnet wieder. `z` zeigt das Board im Vollbild.
- **Tabelle** („Liste | Board | Tabelle“): dieselben Zeilen wie die Liste,
  je Feld eine Spalte. „Spalten“ wählt sie: Zustand, Priorität, Projekt,
  Tags, Start, Fällig, Geplant, Erstellt, Geändert, Erledigt, Schätzung,
  Ist, Rest (Schätzung − Ist), Blocker und jede Property; ein Kopf lässt
  sich ziehen, um die Spalte zu verschieben. Eine Aktionsgruppe zeigt
  Schätzung, Ist und Rest ihres ganzen Teilbaums, ein Gruppenkopf die
  Summen seiner Zeilen, die letzte Zeile die Summe über alles; Ist zählt
  jede Uhr, eine laufende bis jetzt, also dieselbe Zahl wie der Bericht.
  Ein Klick auf einen Kopf sortiert danach, ein zweiter umgekehrt
  (Properties, Ist und Tags sortieren noch nicht). Eine Perspektive merkt
  sich ihre Spalten auf dem Server, sonst merkt sie sich dieser Browser.
- **Bearbeiten in der Tabelle:** ein Klick auf eine Zelle bearbeitet sie
  dort: Zustand und Priorität als Knöpfe (ihre Kürzel wählen sofort),
  Daten, Schätzung und eine Property als Feld (Enter oder Verlassen
  schreibt, leer nimmt den Wert weg), Tags als Chips mit ✕ und ein Feld,
  das einen Tag per Name hinzufügt (⌫ im leeren Feld nimmt den letzten).
  Ist, Erstellt, Geändert, Projekt, Erledigt und Blocker werden nur
  gezeigt. Mit der Tastatur wählen ← → eine Zelle der gewählten Zeile,
  Enter öffnet sie, Esc schließt ohne zu schreiben.
- **Matrix** („Liste | Board | Tabelle | Matrix“; auf einem schmalen
  Bildschirm ein Menü): die
  [Eisenhower-Matrix](concepts.md#eisenhower-matrix), zwei mal zwei, oben
  wichtig, links dringend: „Wichtig und dringend“ (erledigen), „Wichtig,
  nicht dringend“ (planen), „Dringend, nicht wichtig“ (abgeben) und
  „Weder wichtig noch dringend“ (lassen). Jeder Quadrant ist eine kleine
  Tabelle mit der Aufgabe, ihrem Zustand als Chip, Priorität,
  Fälligkeit, Markierung und dem Dringend-Tag. Ein Klick auf einen Kopf
  sortiert diesen Quadranten, ein zweiter umgekehrt, ein dritter nimmt
  die Sortierung weg; ohne sie steht zuerst, was den ersten Zustand
  seines Ablaufs schon verlassen hat. Unteraufgaben stehen flach, jede
  in ihrem eigenen Quadranten, und „Anordnen“ ist ausgeblendet: die
  Matrix gruppiert und sortiert selbst. Dass eine Perspektive eine
  Matrix ist, steht auf dem Server; sonst merkt sich dieser Browser die
  Wahl, ebenso die Sortierung je Quadrant und die Breite des Streifens.
- **„Nicht eingeordnet“** ist ein Streifen links der Matrix mit den
  Aufgaben ohne Priorität: die dringenden zuerst, dann die neuesten,
  beim Scrollen mehr. Sein Suchfeld versteht die
  [Suchsprache](search.md) und engt nur den Streifen ein. Er faltet sich
  zu einem schmalen Balken mit Anzahl; an seiner Kante lässt sich die
  Breite ziehen (ein Doppelklick setzt sie zurück). Auf einem schmalen
  Bildschirm liegt er gefaltet über der Matrix.
- **Einordnen in die Matrix:** eine Zeile, oder mehrere ausgewählte, auf
  einen Quadranten oder den Streifen ziehen, oder `1` bis `4` für einen
  Quadranten und `0` für den Streifen drücken. Geschrieben werden nur
  Felder, die die Aufgabe schon hat. Die obere Reihe setzt Priorität A,
  wenn die Aufgabe nicht schon wichtig ist, die untere C, der Streifen
  nimmt die Priorität weg. Auf der dringenden Seite bekommt eine
  Aufgabe, die noch nicht dringend ist, das Dringend-Tag; ohne eines die
  Markierung, wenn sie zählt; ohne beides fragt eine kleine Leiste nach
  dem Fälligkeitsdatum („heute“, „morgen“, „diese Woche“ oder ein
  Datum). Beim Verlassen der dringenden Seite geht das Dringend-Tag,
  mit jedem Tag darunter, und die Markierung, wenn sie zählt; eine
  Aufgabe, die durch ihr Fälligkeitsdatum dringend ist, fragt nach einem
  neuen („nächste Woche“, „in einem Monat“, ein Datum oder „ohne
  Datum“). Esc oder „Abbrechen“ schreibt dort nichts. Während des
  Ziehens zeigt der Kopf jedes Quadranten Zonen, die es genauer sagen:
  oben `A | B`, unten `C` (`A` und `B | C`, wenn nur A wichtig ist), auf
  der dringenden Seite „fällig …“ oder das Tag, auf der anderen „Datum
  ändern …“ oder „Tag weg“. Ein Datum macht nur innerhalb der Warnfrist
  dringend, ein gewähltes Datum kann die Aufgabe also in einem anderen
  Quadranten lassen; die Statuszeile sagt dann, wie viele nicht dort
  gelandet sind, wo sie abgelegt wurden. Ziehen braucht eine Maus.
- **„Regel“** über der Matrix sagt, was als wichtig und dringend gilt.
  In einer Perspektive ist es ein Menü mit ihren eigenen drei
  Einstellungen, jede auch „wie im Konto“; sonst führt es zu
  Einstellungen › „Matrix“.

### Details

Für die gewählte Aufgabe: Ort, Titel, ID (mit Knopf zum Kopieren),
Priorität, Verfügbarkeit mit jedem Grund, Zustand, erledigen / verwerfen /
wieder öffnen, Markierung, Projekt, Daten, Wiederholung, Erinnerungen,
Tags, Notiz (als Org oder Markdown gerendert; Stift oder Doppelklick
bearbeitet sie, Checkboxen sind klickbar, `samu:`-Links öffnen die
Aufgabe), Properties, Links, Blocker, Anhänge, Kommentare, Zeit, Serie
einer Gewohnheit, Logbuch. Das Layout eines Scopes kann Teile davon
wegklappen.

Start, Fällig und Geplant haben je einen Tag und daneben eine Uhrzeit.
Ohne Uhrzeit ist es ein ganzer Tag. Ein geänderter Tag behält die
Uhrzeit, eine geänderte Uhrzeit den Tag; die Uhrzeit gilt in der Zone
des Kontos.

`]` (oder ⤢, oder ein Doppelklick auf ihre Zeile) zeigt die Aufgabe über
die mittlere und rechte Spalte, den Text in lesbarer Breite.

**Checkliste:** unter der Notiz, überschrieben „Checkliste“ mit
`erledigt/alle`, sobald es Punkte gibt. Jeder Punkt ist eine Zeile mit
Checkbox und Feld; Enter in einem Feld macht darunter den nächsten Punkt,
Rücktaste in einem leeren löscht ihn und springt zurück, Alt+↑ / Alt+↓ oder
Ziehen am Griff verschiebt ihn, und mehrere eingefügte Zeilen zerfallen in
Punkte (siehe [Konzepte](concepts.md#checklisten)). „↳“ macht aus einem
Punkt eine Unteraufgabe, ✕ löscht ihn. Das Feld „Punkt hinzufügen …“ am
Ende behält den Cursor für den nächsten. „↳ Alle in Unteraufgaben“ macht
die ganze Liste zu Unteraufgaben, „↴ Alle Unteraufgaben in Punkte“ tut das
Umgekehrte für die schlichten Unteraufgaben; eine, die kein Punkt werden
kann, bleibt und wird genannt. Am Inspektor einer Unteraufgabe tut
„In Checkpunkt umwandeln“ das für sie allein. Eine Zeile in der Liste
zeigt `☑ 2/5`. Das Layout eines Scopes kann die Checkliste wegfalten.

Kommentare werden wie die Notiz gerendert und zeigen ihren Autor, mit
„Agent“ markiert, wenn ein Agent sie geschrieben hat. Was eine Sitzung
deiner Art geschrieben hat, kannst du bearbeiten und löschen. Darunter
nimmt ein Feld Text und Dateien: einfügen, hineinziehen, auswählen oder
mit „● Aufnehmen“ Ton aufnehmen.

Unter dem Player einer Aufnahme steht ihr Transkript, sobald es eines
gibt. Hat der Server einen Transkript-Dienst, bittet „Transkribieren“
darum und „Neu transkribieren“ um ein neues; solange der Server daran
arbeitet, steht das da, und ein Fehlschlag zeigt seinen Grund mit
„Erneut versuchen“.

![Eine Sprachnotiz in der Inbox; der Inspektor zeigt den Player, darunter das Transkript und „Neu transkribieren“](img/web-voice-note.png)

Nennt der Server einen [Editor für Zeichnungen](self-hosting.md#zeichnungen),
öffnet „Zeichnung …“ neben „● Aufnehmen“ ihn über der Seite. Nichts
entsteht, bevor du speicherst; die erste Speicherung hängt die Zeichnung
an die Aufgabe oder das Projekt, benannt nach ihr, und jede weitere
ersetzt ihre Datei. „Zeichnung bearbeiten“ an einer Zeichnung öffnet sie
wieder. Hat inzwischen jemand dieselbe Zeichnung woanders gespeichert,
wirst du gefragt, bevor etwas geschrieben wird: deine als zweite
Zeichnung behalten, überschreiben oder nicht speichern. Ohne Editor ist
eine Zeichnung ein Bild unter den Anhängen.

Eine Zeichnung kann im Text stehen. „Zeichnung …“ unter einer Notiz, die
du bearbeitest, im Feld eines neuen Kommentars und neben einem Kommentar,
den du bearbeitest, oder Alt+Z in einem dieser Felder öffnet den Editor;
die erste Speicherung hängt die Zeichnung an die Aufgabe oder das Projekt
und setzt ihren Link auf eine eigene Zeile, wo die Schreibmarke stand:
`![](samu:<id>)` in Markdown, `[[samu:<id>]]` in Org. Eine Notiz oder ein
Kommentar zeigt einen solchen Link auf ein Bild unter den Anhängen als
das Bild, unter einer Zeichnung mit „Zeichnung bearbeiten“, und zeigt die
neue Datei, sobald sie gespeichert ist. Derselbe Link von Hand
geschrieben gilt für jedes angehängte Bild; ein Link auf eine andere
angehängte Datei öffnet diese Datei. Den Link zu löschen lässt die
Zeichnung unter den Anhängen.

### Viele auswählen

Strg- oder ⌘-Klick nimmt eine Zeile dazu, Umschalt-Klick einen Bereich,
Leertaste die aktuelle Zeile, Strg+A alle gezeigten (nochmal: keine). Eine Leiste bietet dann erledigen, wieder
öffnen, verwerfen, markieren, verschieben, Tag an/aus, Zustand, Datum
(fällig/geplant/Start: heute, morgen, ein Tag, leeren), „Bearbeiten …“
und löschen. Die Auswahl lässt sich auf ein Projekt oder die Inbox in der
Seitenleiste ziehen.

Eine Aufgabe mit offenen Aufgaben darunter zu erledigen oder zu verwerfen
fragt zuerst, auf welchem Weg auch immer (der Kreis, der Inspektor, das
Menü, `x`, die Board-Spalte „Erledigt“, die Leiste): „Mit erledigen“
(Enter), „Herausholen“ oder „Abbrechen“, siehe
[Konzepte](concepts.md#erledigen-mit-offenen-aufgaben-darunter). Eine
Auswahl bekommt eine Frage für alle („2 der 5 Aufgaben haben offene
Unteraufgaben“); offene Aufgaben, die selbst gewählt sind, zählen nicht.

„Bearbeiten …“ (oder `e`) öffnet einen Dialog für alle gewählten
Aufgaben: ohne Titel, mit den Chips, die alle gemeinsam haben (✕ oder
Rücktaste nimmt einen von jeder; beim Projekt heißt das: in die Inbox),
und einer Zeile in der Syntax der [Schnellerfassung](quick-capture.md),
die jeder etwas hinzufügt, etwa `@besorgung d:fr`.

### Kopieren und exportieren

„Kopieren“ im Kontextmenü einer Aufgabe oder der Auswahl legt die
Aufgaben in die Zwischenablage; „Exportieren“ speichert sie als Datei,
benannt nach Ansicht und Tag. Die Leiste über einer Auswahl bietet beides
unter „Kopieren …“. Fünf Formen:

- **IDs**: die vollen IDs, durch Leerzeichen getrennt, für `samu bulk …`.
- **Text (Markdown)**: `- [ ] Titel`, `- [x]` wenn erledigt; eine
  Unteraufgabe, die mit ihrer Elternaufgabe ausgewählt ist, steht
  eingerückt darunter.
- **Org**: eine Überschrift je Aufgabe, wie [`samu export-org`](cli.md)
  sie schreibt, mit Schlüsselwort, Priorität, Tags,
  `DEADLINE`/`SCHEDULED` und einer Schublade mit der ID.
- **TSV**: eine Kopfzeile, dann id, Titel und die Spalten der Tabelle;
  landet beim Einfügen in einer Tabellenkalkulation in Spalten.
- **JSON**: die Aufgaben, wie `samu show --format json` sie ausgibt.

Die Reihenfolge ist die gezeigte. „Link kopieren“ steht ebenfalls unter
„Kopieren“.

### Statuszeile

Konto und Gerät, die laufende Uhr mit Aufgabe und Zeit (Klick hält sie
an), und ob die Live-Aktualisierung (`/events`) verbunden ist. Wer eine
Uhr auf einer Aufgabe startet, deren [Timebox](concepts.md#timeboxes) zu
ist, liest hier, wann die Box aufgeht.

## Ansichten

| Ansicht | |
|---|---|
| Forecast | überfällig, heute, markiert, die nächsten Tage und später, mit Terminen, eine Aufgabe mit Uhrzeit steht zwischen ihnen; die Einstellungen bestimmen, wie viele Tage und was erscheint |
| Kalender | siehe [unten](#kalender) |
| Stuck | aktive Projekte ohne verfügbare Aufgabe |
| Review | Ordner, Tags und Projekte, deren Review fällig ist; `R` markiert die Gruppe der gewählten Zeile als geprüft |
| Bericht | drei Reiter, „Erledigt“, „Bearbeitet“ und „Zeit“, über eine Spanne (heute, gestern, diese oder letzte Woche, dieser Monat, 30 Tage, frei), gruppiert nach Aufgabe, Projekt, Ordner, Tag oder Datum, mit einem Filter in der Suchsprache |

### Kalender

Tag, Woche, Monat oder Liste, umgeschaltet im Kopf und gemerkt im
Browser; ‹ Heute › blättert.

- **Tag** und **Woche**: ein Raster ab 7 Uhr mit einer Linie für jetzt
  und einem Band für Ganztägiges. Termine in der Farbe ihres Kalenders
  (vorläufige schraffiert); Aufgaben mit geplanter Uhrzeit gestrichelt, so
  lang wie ihre geplante Dauer, sonst ihre Schätzung, sonst 30 Minuten.
  Ein Block, der für Uhrzeit und Titel zu schmal ist, zeigt nur den
  Titel; die Uhrzeit steht am Raster und im Tooltip.
- **Monat**: sechs Wochen, Montag bis Sonntag. Jeder Tag zeigt seine
  Termine (ganztägige zuerst) und darunter die für ihn geplanten
  Aufgaben; was nicht hineinpasst, steht als „+N“ da. Ein Klick aufs
  Datum öffnet den Tag, auf einen Eintrag öffnet ihn, auf eine freie
  Stelle legt einen ganztägigen Termin an. Ein Termin über mehrere Tage
  steht an jedem von ihnen. Die Zeile einer Aufgabe lässt sich auf einen
  anderen Tag ziehen: sie behält ihre Uhrzeit, und ohne Uhrzeit bleibt
  sie für den ganzen Tag geplant. Eine Zeile, die nur eine Fälligkeit
  zeigt, lässt sich nicht ziehen. In einem schmalen Monat zeigt eine
  Zeile den Titel ohne die Uhrzeit.
- **Fällige**, der Schalter neben den Ansichten, zeigt dazu die offenen
  Aufgaben an ihrem Fälligkeitsdatum, in der Farbe von „bald fällig“ oder
  rot, sobald sie überfällig sind: mit Uhrzeit als kurzer Block in Tag
  und Woche, an einem ganzen Tag als Zeile in Monat und Liste. Ist er an,
  zeigt das Band von Tag und Woche auch die Aufgaben, die für einen
  ganzen Tag geplant oder an ihm fällig sind. Eine Aufgabe, die an
  derselben Stelle geplant und fällig ist, ist ein Eintrag mit der Marke
  „fällig“. Gemerkt im Browser.
- **Aufgaben**, der Schalter daneben, zeigt links vom Kalender einen
  Streifen mit Aufgaben, denselben wie in der Matrix: eine eigene Suche,
  mehr Zeilen beim Scrollen, zugeklappt mit ▾, die Breite am Rand
  gezogen, auf schmalem Bildschirm zugeklappt über dem Kalender. Das
  Auswahlfeld über der Suche sagt, woher die Aufgaben kommen: Heute, die
  Inbox, eine Perspektive (keine aus Blöcken) oder eine Timebox. Er zeigt, was dort
  offen und verfügbar ist und noch keine Uhrzeit hat; eine Aufgabe, die
  für einen ganzen Tag geplant ist, bleibt darin, mit ihrem Tag. Ohne
  Inspektor hat die Woche mehr Platz: `i` schließt ihn.
  - **Eine Zeile in die Stunden ziehen** (Tag oder Woche) plant die
    Aufgabe für diese Zeit, auf die Viertelstunde unter dem Zeiger; ein
    Block zeigt Platz und Uhrzeit, bevor du loslässt. **Ins Band**
    darüber oder auf einen Tag des Monats plant sie für den ganzen Tag.
    Mehrere ausgewählte Zeilen gehen zusammen, in den Stunden
    hintereinander in der Reihenfolge des Streifens, jede beginnt auf
    einer Viertelstunde.
  - **Der Block einer Aufgabe** lässt sich auf eine andere Zeit oder
    einen anderen Tag ziehen, ins Band oder zurück auf den Streifen; das
    nimmt das geplante Datum weg. Am unteren Rand gezogen, ändert sich
    seine Länge: das ändert die geplante Dauer, wenn die Aufgabe eine
    hat, sonst die Schätzung. Ein Block, der nur eine Fälligkeit zeigt,
    lässt sich nicht ziehen.
  - Das Ziehen ändert nur „Geplant“ und die Länge, nie „Fällig“ oder
    „Start“.
  - `p` fragt nach dem geplanten Tag der ausgewählten Zeilen, der
    gezeigte Tag steht schon darin: Enter nimmt ihn.
- **Termine verschieben**: In einem beschreibbaren Kalender lässt sich
  der Block eines Termins auf eine andere Zeit oder einen anderen Tag
  ziehen, und sein unterer Rand bestimmt, wann er endet, beides auf die
  Viertelstunde. Ins Band gezogen wird er ganztägig, ein ganztägiger
  Balken in den Stunden ein Termin von einer Stunde; ein Balken behält
  die Zahl seiner Tage. Im Monat geht eine Zeile auf einen anderen Tag
  und behält ihre Uhrzeit. Bei einem Termin einer Serie fragt nach dem
  Loslassen ein kleines Menü „Nur dieser“, „Dieser und folgende“ oder
  „Alle“, „Nur dieser“ ist gewählt; Esc nimmt den Zug zurück. „Alle“
  verschiebt die ganze Serie ab ihrem ersten Termin um so viel, wie das
  Vorkommen verschoben wurde. Termine nur lesbarer Kalender
  (ICS-Abos) und Einladungen lassen sich nicht ziehen, so wie sie sich
  im Blatt nicht bearbeiten lassen.
- **Timeboxes** ([Konzepte](concepts.md#timeboxes)) stehen in Tag und
  Woche als getönte Bänder hinter allem, in der Farbe der Box, mit ihrem
  Titel und ihren Zeiten oben. Ein Klick auf den Titel öffnet ein Menü:
  „Als Quelle der Leiste“, beim Vorkommen einer Vorlage „Diesmal
  auslassen“, bei einem Block „Bearbeiten …“ und „Block löschen“ (bei
  einem verschobenen Vorkommen „Wieder wie die Vorlage“). Den Titel zu
  ziehen verschiebt das Vorkommen, seine Unterkante dehnt es; ein
  verschobenes oder gedehntes Vorkommen einer Vorlage wird ein Block für
  diesen Tag. „+ Block“ in der Werkzeugleiste und dann ein Klick in den
  Tag legt einen Block von einer Stunde an und öffnet ihn: Name, Farbe,
  Zeiten und eine Regel (eine Suche; leer nimmt jede Aufgabe). Der Rest
  des Bands nimmt Klicks und Drops wie das Raster. Der Streifen einer Box
  zeigt ihre Aufgaben, auch die, die sie gerade ausblendet, damit sich
  ihre Zeit vorher planen lässt; als Quellen bietet er die Vorlagen und
  dann die kommenden Blöcke an. Eine Aufgabe ins Band zu ziehen plant sie
  dort und legt sie damit in diesen Block; passt sie nicht zu seiner
  Regel, sagt es die Meldungszeile, und der Drop bleibt. Monat und Liste
  zeigen keine Bänder, und der Kalender zeigt auch ausgeblendete
  Aufgaben.
- **Sonnenstand**: mit einem Ort in den Kalender-Einstellungen ist die
  Stundenskala von Tag und Woche in drei Tönen hinterlegt, Nacht,
  bürgerliche Dämmerung und Tag, nach dem ersten gezeigten Tag, und jede
  Tagesspalte hat eine feine Linie bei Sonnenauf- und -untergang, hinter
  allem anderen. Weit im Norden folgt die Skala der Polarnacht
  (höchstens Dämmerung um Mittag), der Mitternachtssonne (durchgehend
  Tag) und der weißen Nacht (Dämmerung statt Nacht). Ohne Ort ist nichts
  hinterlegt; Monat und Liste zeigen davon nichts.
- **Liste**: ab heute, nur die Tage, an denen etwas ist, mit denselben
  Einträgen wie im Monat; zuerst 30 Tage, „Mehr“ lädt die nächsten 30.
  Zum Lesen und Springen; bearbeitet wird über das Blatt.

Das Blatt eines Termins nennt seine Erinnerungen („10 Min. vorher“, „am
Vortag um 09:00“ bei einem ganztägigen). Das Formular eines neuen oder
geänderten Termins hat denselben Wiederholungs-Editor wie Aufgaben
(täglich, wöchentlich an Wochentagen, monatlich am Tag oder am n-ten
Wochentag, jährlich, ein Intervall und ein Ende: nie, an einem Datum oder
nach N Mal). Eine Regel, die der Editor nicht darstellen kann, bleibt als
Text stehen und unverändert, bis man sie ersetzt.

## Einstellungen

„Einstellungen“ (`g s`) hat diese Abschnitte:

- **Scopes**; **Timeboxes** (die Vorlagen; Blöcke stehen im Kalender):
  Name, Farbe, Fenster (wie der Zeitplan eines
  Scopes), die Suche als Chips und freier Text, wie viele offene Aufgaben
  sie gerade hält, die ersten davon mit Titel, und wie viele sie ausblendet, „Außerhalb ihrer
  Zeiten ausblenden“, Reihenfolge (↑ ↓) und Löschen; **„Projekte und Ordner“** (Symbole, „Nur im Scope“);
  **Tags** (Status; Ablauf und Standard-Ablauf; Taste und Notiz eines
  Zustands, siehe [Abläufe](concepts.md#abläufe-und-zustände)); **Forecast** (mit der Uhrzeit,
  zu der sich Erinnerungen an Daten ohne Uhrzeit melden).
- **„Kalender“**: Quellen, Farben, der Standardkalender für neue Termine
  und der **Ort für den Sonnenstand** als „Breite, Länge“ in Grad (etwa
  `52.52, 13.40`; leer für keinen). Er wird auf zwei Nachkommastellen
  gehalten, etwa einen Kilometer, und steht im Konto, gilt also auf
  jedem Gerät.
  Der Editor eines CalDAV-Kalenders bietet „Weitere Kalender von *Host*“:
  die übrigen Kalender auf diesem Server, gefunden und hinzugefügt mit
  Nutzer und Passwort, die dieser schon hat (sie verlassen den Server
  nie), jeder mit einer Farbe; schon vorhandene sind ausgegraut. Ein
  schreibbarer CalDAV-Kalender hat „ICS-Datei importieren …“: Jeder
  Termin der Datei geht unverändert an den Server des Kalenders (samt
  Erinnerungen und Teilnehmern), einer mit derselben UID ersetzt den
  vorhandenen, und das Ergebnis nennt, wie viele angelegt, ersetzt,
  übersprungen und gescheitert sind. Kalender abrufen braucht einen
  [geheimen Schlüssel](self-hosting.md#der-geheime-schlüssel) auf dem
  Server.
- **„Erinnerungen“**: „Erinnerungen an Termine“ und „Erinnerungen an
  Aufgaben“, anfangs beide aus, und „Ende einer Timebox“, anfangs an, alle
  nur in diesem Browser gemerkt. Das letzte meldet sich, wenn eine Uhr auf
  einer Aufgabe einer [Timebox](concepts.md#timeboxes) läuft und deren
  Zeit um ist; es steht auch in der Statuszeile.
  Eingeschaltet fragt die Seite einmal nach der Erlaubnis für
  Benachrichtigungen und zeigt eine Browser-Meldung, wenn eine Erinnerung
  fällig ist; ein Klick öffnet Aufgabe oder Termin. Was bis zu zehn
  Minuten vor dem Öffnen der Seite fällig war, kommt einmal nach, und ein
  zweiter Tab meldet es nicht noch einmal. Ist kein Tab der
  Web-Oberfläche offen, kommt nichts.
- **„Matrix“**: was die [Eisenhower-Matrix](concepts.md#eisenhower-matrix)
  als wichtig nimmt (Priorität „A oder B“ oder „nur A“) und, neben einem
  nahen Fälligkeitsdatum, als dringend: das Dringend-Tag, und ob
  markierte Aufgaben zählen. Im Konto gespeichert, gilt also auf jedem
  Gerät.
- **Properties** (Link-Vorlagen je Schlüssel); **„Vorlagen“** (Vorlagen
  und ihre Tasten); **„Tastatur“** (Tastenbelegung).
- **„Export“**: eine Liste als Datei, ohne vorher Zeilen auszuwählen: die
  Inbox, ein Projekt oder eine Perspektive (im gewählten Scope, mit oder
  ohne Erledigtes und Verworfenes) in einer der Formen aus
  [Kopieren und exportieren](#kopieren-und-exportieren), oder „Alles“:
  das ganze Konto als JSON, ohne die Dateien der Anhänge (die volle
  Sicherung macht `samu export`).
- **„Konto“**: „Demodaten holen“ holt den Demo-Inhalt ins Konto (in ein
  leeres alles, sonst unter einen Ordner und einen Tag „Demo“), und ein
  registriertes Konto löscht sich dort mit seinem Passwort („Konto
  löschen“).

## Sprache

Die Seite ist englisch, bis man wählt. Das Kontomenü, und die
Anmeldeseite unter ihren Formularen, wählt die Sprache dieses Browsers:
„System“ (Deutsch, wenn der Browser Deutsch bevorzugt, sonst Englisch),
„Deutsch“ oder „English“. Die Wahl wird nicht gesynct; die Seite lädt in ihr neu, und
Daten folgen ihr. Die [Suchsprache](search.md) versteht beide Sprachen,
gleich was gewählt ist. Die Tasten bleiben in beiden dieselben. Namen,
die man selbst vergibt (Projekte, Tags, Zustände eines Ablaufs), werden
nicht übersetzt, und Fehlermeldungen des Servers bleiben englisch.

## Tasten

`?` zeigt die Belegung. Die Vorgaben:

| Taste | |
|---|---|
| `j` `k`, ↓ ↑ | nächste / vorige Aufgabe |
| Enter | öffnen |
| Leertaste | Aufgabe auswählen |
| Strg+A | alle gezeigten Aufgaben auswählen, nochmal keine |
| `x` | erledigen / wieder öffnen |
| `s` | nächster Zustand (reihum) |
| `t` + Taste | einen Zustand über seine Taste wählen |
| `f` | markieren |
| `c` | Uhr an der Aufgabe starten / anhalten |
| `e` | mit Zeichen bearbeiten (`@tag #projekt !A d:fr …`) |
| `m` | verschieben (Refile): unscharfe Suche über Inbox, Projekte und Aktionsgruppen; Enter verschiebt, Tab macht sie zum Kind |
| `>` `<` | einrücken / ausrücken |
| Umschalt+↑ Umschalt+↓ | eine Stelle nach oben / unten |
| `N` | neue Unteraufgabe |
| `n` | erfassen |
| `C` + Taste | mit einer Vorlage erfassen |
| `r` | Sprachnotiz |
| `/` | suchen |
| `R` | Projekt als geprüft markieren; im Review Ordner, Tag oder Projekt der gewählten Zeile |
| Entf | löschen … |
| Umschalt+F10, Rechtsklick | das Menü der Aufgabe |
| Alt+← Alt+→ | im Board: Karte eine Spalte weiter |
| `z` | Board im Vollbild |
| ← → Enter | in der Tabelle: Zelle wählen, bearbeiten (Esc bricht ab) |
| `1` `2` `3` `4`, `0` | in der Matrix: die Aufgabe in einen Quadranten einordnen (erledigen, planen, abgeben, lassen) oder zurück zu „Nicht eingeordnet“ |
| `p` | im Kalender mit dem Streifen der Aufgaben: die ausgewählten Aufgaben für den gezeigten Tag planen, oder einen anderen |
| `[` | Seitenleiste: Leiste mit Spalte, nur Leiste, weg |
| `]` | Aufgabe über die ganze Breite |
| `i` | Inspektor: auf, zu |
| `w` | Fenster: wählen, was von Leiste und Inspektor zu sehen ist |
| `F`, `W` | auf Ordner, Projekt oder Tag fokussieren; Fokus aufheben |
| `o` | springen: unscharfe Suche über Ansichten, Perspektiven und die Projekte, Ordner und Tags, die der Scope zeigt (Projekte und Ordner mit Pfad); Enter öffnet |
| `g i`, `g f`, `g m`, `g p`, `g a`, `g r`, `g z`, `g k`, `g s` | zu Inbox, Forecast, Markiert, Projekte, Tags, Review, Bericht, Kalender, Einstellungen |
| Escape | zurück |

Mit einer Auswahl wirken `x`, `f`, `m`, `s`, `t`, `e`, Entf und die
Tasten der Matrix auf alle gewählten Aufgaben. Jede Belegung lässt sich unter „Tastatur“ ändern
(gespeichert im Konto, also bekommt sie jeder Browser; auf der
Kommandozeile `samu settings set keys`).

## Adressen

Die Adresszeile zeigt immer, was die Seite zeigt; so lässt sich jeder
Stand als Lesezeichen ablegen oder als Link verschicken:

- die Ansicht ist der Pfad: `/` (Inbox), `/v/projects`, `/v/today`,
  `/v/forecast`, `/v/calendar`, `/v/flagged`, `/v/stuck`, `/v/review`,
  `/v/report`; ein Projekt oder eine Perspektive ist `/o/<id>`;
- die Query ergänzt `q=` (die Suche, wie man sie tippt), `scope=<id>`
  (oder `scope=none`), `show=remaining` oder `show=all`, im Kalender
  `mode=day|week|month|list` und `day=2026-12-01`, und `open=<id>` für die
  offene Aufgabe, mit `full=1`, wenn sie das Fenster füllt.

`/?q=@home&show=all` listet alle Aufgaben mit dem Tag `home`, erledigte
eingeschlossen. Ein Projekt, Tag oder Ordner in `q` wird beim
Öffnen der Seite über seinen Namen gesucht. Ein Wechsel der Ansicht ist
ein Schritt in der Geschichte des Browsers; „Zurück“ führt zur vorigen.

## Links von außen

`/o/<id>` öffnet ein Objekt. Auf einem Rechner mit installierter
Kommandozeile öffnen auch `samu:`-Links aus anderen Programmen hier (siehe
[Kommandozeile](cli.md#links-öffnen)).

## Live

Die Seite folgt `/events`, solange der Tab sichtbar ist: Was sich auf
einem anderen Gerät ändert, erscheint ohne Neuladen.
