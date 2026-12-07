# Android app

A native app (Kotlin and Jetpack Compose) on top of the same Rust core as
the server, so availability, quick capture, clocks and habits are computed
the same way on the phone, also offline. The interface speaks German or
English (see [Language](#language)); this page uses the English labels.
Building it is described in [`android/README.md`](../android/README.md).

## Installing

The app is published on
[GitHub Releases](https://github.com/clarknovalis/samudo/releases):
download `samudo-<version>.apk` from the latest release and open it on the
phone (Android 8 or later, 64-bit ARM). Every release is signed with the
same key, so a newer version installs over the old one and keeps its
data.

**Updates with [Obtainium](https://github.com/ImranR98/Obtainium):** "Add
app", the URL `https://github.com/clarknovalis/samudo`, "Add". Obtainium
then checks the releases and offers each new version.

**Check the signature** before the first install if you like: the
certificate's SHA-256 is

```
04:72:BC:07:C9:29:ED:F6:2E:43:1E:23:77:2F:01:C4:63:41:20:2D:98:A0:D0:A0:74:37:FB:9B:AC:80:F3:AF
```

`apksigner verify --print-certs samudo-<version>.apk` prints it (as hex
without colons), and [AppVerifier](https://github.com/soupslurpr/AppVerifier)
compares it on the phone.

**Coming from an app you built yourself** before release 0.1.0, which
carried your own debug key: Android does not install over a different
signature. Let the outbox empty first (sync, the menu ⋮ shows what
waits), uninstall the old app, install the release and sign in again;
widgets have to be added again.

**Building it yourself** ([`android/README.md`](../android/README.md)):
a debug build is called "samudo dev" with the package `de.samudo.app.dev`.
It installs beside the release app, with its own cache and its own
sign-in; the broadcasts of [Tasker](#automation-with-tasker) still go to
`de.samudo.app`.

## Signing in

Either with server, account, password and a device name, or by **pairing**:
in the web UI open the account menu, "Pair a phone", and scan the QR code
with the app (or use `samu pair phone` on the command line). The code works
once, for ten minutes. The app keeps only the session token.

## Offline first

Every change goes into the **outbox** first and is sent with the next
sync: when the app opens, after every change, when you pull a list down
and every 15 minutes while there is a network. A dot at the title shows
that something waits; the menu (⋮) says how much. Files wait on the phone
and go up before the changes that refer to them. Only deleting needs a
connection.

## The head

One line: the title, the [scope](concepts.md#scopes) as a chip (a tap
picks another) and a menu (⋮) with "Row …", "Sync", "Settings" and, in
the projects, "New project" or folder. "Row …" arranges the fields of
a task's row as in the [web](web.md#list): line 1 with the title, line
2 and "Off" as rows of chips; tap a chip to move it left or right or
into another row. The phone keeps its own choice and starts with the
state before the title, the due date after it and tags below, short. **Pull a list down** to
sync. The tag chips are the first row of the list and scroll away with
it; each filters by one tag and everything below it.

## The bar

The bar at the bottom shows five entries at a time; swipe it sideways for
more, a dot at its edge says it goes on. Without a setting it has
**Inbox**, **Available**, **Forecast**, **Projects** (a tree of folders and
projects that can be created, moved and folded) and **Search**.

Settings › "Bar" decides what it holds, on this phone only: drag an entry
by its handle, hide it with its switch, remove it with ×. "Add" offers
the fixed views (also **Today**, **Flagged**, **Stuck**, **Review** and
**Habits**), your perspectives, projects (search by name) and tags. Inbox
can only be moved. A project, tag or perspective that is deleted or
dropped leaves the bar by itself.

- A **perspective** shows its tasks as a list, with its scope and filter
  as on the web; its chips stand under the title, to look at. Changing a
  perspective stays in the web and the [command line](cli.md). It shows
  its emoji in the bar, without one a funnel. A perspective that is a
  [matrix](concepts.md#eisenhower-matrix) shows as a list grouped by
  quadrant, with "Not sorted" below the four; ⇅ in the head sorts it but
  does not regroup it. In every other list ⇅ offers "Quadrant" as a
  grouping. What counts as important and urgent is set under Settings ›
  "Matrix" for the account, offline too; a perspective's own rule is
  changed in the web or the command line.
- A **block perspective** shows its blocks one by one, as on the web:
  each with its heading and count, its tasks in its own arrangement, a
  task only in the first block that shows it. A note block shows the note
  of its project or task; tick its checkboxes, or tap ✎ to edit it. Tap a
  block's heading to fold it, ↗ at its right opens what it refers to; an
  empty block starts folded. The row above the blocks sets one filter for
  all of them, "Per block" being each block's own; it holds until you
  leave the list.
- A **project** opens as from the tree, a **tag** shows the available
  tasks with it.

Every group heading of a list folds with a tap; a long press leaves only
that one open. The phone remembers what is folded, per list.

## Search

Search takes the [search language](search.md), in German or English.
While you type, the list under the field offers kinds, projects, tags,
folders, states and dates for the word at the cursor, also offline; a tap
takes one. A recognised word becomes a **chip in the field**: a tap
negates it, × removes it.

The empty field shows five quick filters ("Flagged", "Due today",
"Overdue", "No project", "Done today"), the last five searches on this
phone and your perspectives. With at least one chip or word, "☆ As
perspective" saves the search as a perspective (emoji and name) and opens
it.

## Working with tasks

- **Rows** have a round check; swipe right or tap the check to complete
  (or reopen). **Swipe left** flags or unflags. Tap a row to open the task.
- **Undo:** after completing, flagging, unflagging or dropping from a
  list, a bar at the bottom says so ("3 completed" for a selection) and
  offers "Undo" for a few seconds. Until it is gone the change waits on
  the phone; undo takes it back out of the outbox, so the server never
  sees it (no logbook entry, no next task of a repetition). If a sync has
  already sent it, undo writes the opposite change instead.
- **Open tasks below:** completing or dropping a task with open tasks
  below, in any of these ways, asks first in a sheet: "Complete them too",
  "Lift out" or "Cancel" (see
  [Concepts](concepts.md#completing-a-task-with-open-tasks-below)), once
  for a whole selection. It works offline; "Undo" takes back everything
  the answer changed, lifted tasks included.
- **Long press** opens the task's menu: "Edit", "Add subtask", "Flag",
  "Defer until …", "Move …" (into the inbox or a project, children go
  along) and "Select". A habit keeps its own menu.
- **Edit** shows the title in its own field, what is set as chips (✕
  marks one for removal, ↶ takes that back) and a line in
  [quick capture](quick-capture.md) syntax with offers and a preview of
  what it adds. "Save" writes it all at once, also offline.
- **Selecting many:** "Select" in a task's menu, or in the menu (⋮) of the
  head, starts picking; taps then add or remove tasks until ✕ or Back.
  The bar offers complete, flag, move, and under "⋯" reopen, drop, plan,
  dates, tags, state and delete; with exactly one task also edit and the
  clock.
- **The task page** is editable: title, note, defer, due and planned dates,
  estimate, tags and state as chips, the project line moves the task, and
  repetition and reminders. Each date has a day and, beside it, an
  optional time ("time"): its picker sets one, read in the account's
  zone, and "All day" takes it away again. A new day keeps the time.
- **Checklist:** on the task page, below the note, "CHECKLIST" with
  `done/all`. Tap the check to tick an item, tap its text to edit it;
  ↑ and ↓ move it, ✕ deletes it, "Turn into a subtask" makes a task of
  it. The field "Add item …" and "+" add at the end; several lines pasted
  there become several items (see [Concepts](concepts.md#checklists)).
  "All into subtasks" and "All subtasks into items" convert the whole
  list; what cannot become an item stays and is named. On a subtask the
  button "Turn into a checklist item" does it for that one. A row shows
  `☑ 2/5`. It works offline.
- **Comments and attachments** at the bottom: text, a **photo** from the
  camera app, a **recording** ("● Record", asks for the microphone the
  first time) or any **file**. With text it becomes a comment with the
  files on it; without, the files hang on the task. Images preview,
  recordings play, other files open in another app. Under a recording
  stands its transcript; on a server with a
  [transcript service](self-hosting.md#transcripts) "Transcribe" asks
  for it.
- **Clock** ("Time"): total against the estimate, start/stop and the last
  clocks. A running clock shows as a permanent notification with the time
  and "Stop".
- **Habits:** see [Habits](habits.md#app).

## Capture and sharing

- **Capture** opens a sheet with [quick capture](quick-capture.md);
  the preview is computed on the phone, also offline. With
  [several lines](quick-capture.md#several-lines) pasted in, or after the
  switch "Several lines" or "Capture several" in the ⋮ menu, Enter starts a
  new line, the preview lists a task per line and "Add N tasks" makes them
  all.
- **Share to samudo** from any app that shares text: the subject or first
  line becomes the title (editable), below it a quick-capture field for
  project, tags and dates. The rest of the text becomes the note, and every
  `https://`, `mid:` or `catastr:` address a link. Without a session the
  shared text waits until you sign in.
- **`samu:<id>` links** in other apps open the task.

## Voice notes

The round button "●" beside "+ Capture" opens the recorder, and so does
"Voice note" after a long press on the app's icon. It records from the
first moment (it asks for the microphone the first time).

![The recorder while it records, the voice note in the inbox under the title from its transcript, and the recording with its transcript on the task](img/android-voice-note.png)

- **"■ Stop and file"** makes a task "Voice note *date time*" in the
  inbox with the recording on it, also offline. On a server with a
  [transcript service](self-hosting.md#transcripts) what you said then
  becomes the title (its first line) and the note, unless you have
  changed them in the meantime. The scope chosen on the phone fills in
  what it gives new tasks.
- **"Discard"** keeps nothing.
- **"Hand on …"** stops and gives the recording to another app you pick,
  for what is not a task after all; samudo keeps nothing of it.
- Leaving the recorder while it records (home, screen off) files what
  was said, so nothing is lost.
- **Audio shared to samudo** from another app, a recorder for example,
  becomes a voice note the same way.
- **As the digital assistant:** under Settings → Apps → Default apps →
  Digital assistant app choose samudo. The key or gesture that calls
  the assistant (a long press of the side or home key on most phones)
  then opens the recorder, also over the lock screen, where nothing else
  of the app shows. Android gives that role to one app at a time; samudo
  does nothing else an assistant does.
- **On another key:** the shortcut "Voice note" is an app action, so
  whatever can run an app action can open the recorder. On a Samsung
  phone, for example: a routine in Modes and Routines that is started
  manually and runs samudo's action "Voice note", chosen for the side
  key's double press (Settings → Advanced features → Side button). The
  assistant key then stays free for another app.

## Widgets

- **"Today"**: overdue, today, then flagged available tasks. The
  check completes through the outbox, "+" opens capture, a row opens the
  task. For a task with open tasks below the check opens it instead. Redrawn after every sync and when you leave the app.
- **"Habits"**: every open habit; see [Habits](habits.md#widget-habits).

**For a launcher.** At the same moments the app tells the home screen you
have set how the inbox and the day stand, as an explicit broadcast
`de.samudo.app.action.GLANCE` with the integer extras `inbox`, `overdue`,
`today_open` and `today_done`; signed out, they are missing. A launcher
that declares an exported receiver for the action can show the counts.
From Android 14 on the broadcast shares its sender, so the receiver can
check `getSentFromPackage()`.

## Reminders and calendar

Reminders of tasks are set as alarms on the phone and show as
notifications, also without a network. Their "Completed" action
completes the task; for one with open tasks below it reads "Complete …"
and opens the task. Appointments show in the forecast
and in the calendar view (list, day, week); a tap opens the appointment's
sheet, read only, with "Open in calendar app".

**Reminders of appointments** (Settings › "Reminders") are off at first
and apply to this phone only. Switched on, the reminders an appointment
carries in its calendar (VALARM) go off like those of tasks, with title,
time and place; "Later" asks again in an hour, a tap opens the
appointment. If the phone already syncs the calendars through DAVx5, leave
it off, or every reminder comes twice. The appointment's sheet names its
reminders ("15 min before") whether the switch is on or not.

**Timeboxes** ([concepts](concepts.md#timeboxes)) are made in the web or
the CLI; the app follows them. A task a closed box hides is left out of
the lists, Today and the widget; the forecast and the calendar keep it.
While a clock runs on a task of a box, the end of the box goes off as a
notification of the box, "time is up", without "Completed"; *Settings ›
Reminders › End of a timebox* switches that off on this phone. In the
day and week views of the calendar each occurrence of a box, and each
block, is a tinted band behind the appointments and tasks. A tap on its
title lists the box's tasks, those its search matches and those planned
in its time, also the ones it hides now; a tap on one opens it. Boxes and
blocks are made and moved in the web.

**Daylight**: with the account's location (Settings › "Calendar", as
"latitude, longitude", the same field as in the web's settings and on
every device), the hour scale of the day and week views shows night,
twilight and day of the first day shown, and each day's column a fine
line at sunrise and sunset. Without a location nothing is shaded.

## Language

Settings › "Language": "System", "Deutsch" or "English", on this phone
only. "System" follows the phone's language and the app language in
Android's settings (Android 13 and later). A change redraws at once;
widgets and notifications follow when they are next drawn. Error messages
from the server stay English.

## Automation with Tasker

Two broadcasts let other apps (for example Tasker) act on the app, whose
package name is `de.samudo.app`.

**Scope** (follow your context: Do Not Disturb, Wi-Fi, location):

| Field | Value |
|---|---|
| Action | `de.samudo.app.action.SCOPE` |
| Package | `de.samudo.app` |
| Extra | `scope`: a scope's title or id; empty = no scope; `auto` = follow the schedule |

**Capture into the inbox** (as the ring does, also offline): action
`de.samudo.app.action.RING`, extra `text`, optional `recorded_at` in Unix
milliseconds. See [Capture from the Index ring](ring.md#offline-through-tasker).

Try them over adb:

```sh
adb shell am broadcast -a de.samudo.app.action.SCOPE -p de.samudo.app --es scope Work
adb shell am broadcast -a de.samudo.app.action.RING -p de.samudo.app --es text "'Buy milk'"
```

Back to the sign-in screen: `adb shell pm clear de.samudo.app`.

## Watches

A smartwatch is served by an adapter app on the phone, which asks the
app for lists and sends it actions. *Settings → Watches* chooses the
views a watch shows and allows each adapter; until then it reads and
writes nothing. What an adapter speaks is in [Watches](watch.md).
