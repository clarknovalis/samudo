# Command line

`samu` speaks to the server over its API, and covers all of it: every
route has a command. Other clients build on it too: [Emacs](emacs.md) and
the [desktop widget](desktop-widget.md) call `samu` with `--format json`.

`samu help` and `samu <command> --help` list everything; this page shows
the commands by task. Ids can be given in full, by their last eight
characters as `samu list` prints them, or by their start. Objects made in
the same minute share a start; then the command lists the ids it matches
and asks for a longer one.

## Setup

```sh
make install                               # samu into ~/.local/bin
vim ~/.config/samu/config.toml
```

```toml
server = "https://samu.example.org"
account = "private"
device = "laptop"               # the name of this device; the hostname without it
web = "https://samu.example.org" # where samu: links open; the server without it

# What opens a property's value on this device: argv, no shell
[open]
jira = ["my-jira-script", "{value}"]
```

```sh
samu login                        # asks for the password
samu session                      # who and where
samu health                       # does the server answer?
```

Several accounts on one computer are [profiles](profiles.md) in the same
file; `--profile <name>` or `SAMU_PROFILE` picks one.

### Options and environment

| Option | Environment | |
|---|---|---|
| `--server` | `SAMU_SERVER` | the server URL |
| `--account` | `SAMU_ACCOUNT` | the account |
| `--profile` | `SAMU_PROFILE` | a profile of the configuration file |
| | `SAMU_DEVICE` | the device name |
| | `SAMU_CONFIG` | the configuration file (default `~/.config/samu/config.toml`) |
| | `SAMU_STATE` | where session tokens are kept (default `~/.local/state/samu`) |
| | `SAMU_WEB` | the web UI for `samu:` links |
| `--format` | | `plain` (default), `json`, `jsonl`, `tsv`; for `samu list` also `md`, `org` |

Data goes to stdout, messages to stderr.

### Exit codes

| Code | Means |
|---|---|
| 0 | done |
| 1 | something else went wrong |
| 2 | wrong invocation, or a profile that is missing or malformed |
| 3 | not found (also: `samu clock out` with no running clock) |
| 4 | the server could not be reached |
| 6 | not signed in, or signing in failed |
| 7 | `samu done`/`drop` (and `bulk`): a task has open tasks below and no `--children` said what happens to them; nothing changed |

### Pairing a phone

```sh
samu pair phone          # asks for the password, prints a code and a QR code
```

The code is valid once, for ten minutes. Scan it in the Android app, or use
it on another computer with `samu login --code <code>`.

### Agents

An AI assistant or a script should have a session of its own, so that what
it writes is marked as an agent's:

```sh
SAMU_STATE=~/.local/state/samu-agent SAMU_DEVICE=assistant samu login --agent
```

Such a session can be restricted to some folders and projects with all
below them; it then sees nothing else, not even the inbox. Name them by
path as `samu folder list` shows it, a project also by its title, or by
id. A restricted session signs in directly at the server, not through
the local replica.

```sh
samu login --agent --only work/ai                  # read and write there
samu login --agent --only work/ai --read-only      # only read
samu session                                       # shows the grant
```

`samu sessions` lists the account's sessions (never their tokens), and
`samu session end <id>` ends one, from a person's session of the whole
account.

On a server that takes registrations ([self-hosting](self-hosting.md#registration)):

```sh
samu register --info                               # what the server allows
samu register                                      # a demo account; name and password printed once
samu register alice --password-stdin --demo en     # an account of your own
samu demo en                                       # demo content into the signed-in account
samu account delete                                # a registered account, for good
```

## Capturing

```sh
samu add "Call the tiler #Bathroom @phone d:fri ~15m"
samu add "Buy milk" --dry-run          # show, write nothing
samu add --literal "#hashtag in a title"  # the text as the title, word for word
samu add "Sub-step" --parent 4f2a91c3
samu add "Read the log" --note - < log.txt   # the note from stdin
samu add "Draft /weekly"               # with a template
samu add --lines - < list.txt          # a task per line, indented ones below
```

The marks are on [Quick capture](quick-capture.md). Templates:
`samu template list | add | text | remind | key | rename | delete`; a
template's reminder is `planned`, `due:1h`, `defer:30m` or `daily@20:00`.

## Looking

```sh
samu list                      # open tasks with their availability
samu list --available --tag phone
samu list --today              # planned for today or earlier
samu list --flagged
samu list --inbox              # tasks without a project
samu list --project Bathroom --all
samu list --search tiler       # words in title, note or id, no chips
samu list --query "#Bathroom is:flagged tiler"   # the whole search language
samu list --perspective "Quick calls"
samu list --columns state,due,estimate,worked,prop:jira   # as a table
samu list --quadrants          # each task with its quadrant in the matrix
samu projects                  # projects with their availability
samu projects --stuck          # active, with no available task
samu projects --review         # review due
samu reviews                   # folders, tags and projects due for review
samu forecast                  # overdue, today, flagged, next days, later
samu show 4f2a91c3             # one object, all fields
samu show 4f2a91c3 --full      # a task or project with all its view shows:
                               # row, tasks below, comments, files, reminders,
                               # properties, habit; --log adds the logbook
samu log 4f2a91c3              # its logbook
samu logbook --since 1h --kind deleted,moved   # the account's
samu prop 4f2a91c3             # its properties, inherited ones too
samu blockers 4f2a91c3         # the tasks it waits for
```

The chosen [scope](concepts.md#scopes) applies; `--scope <name>` picks
another, `--no-scope` none. Without a scope, what has an own scope is
missing; choose that scope to see it.

`--columns` prints a table with the same column names as the web UI
(`worked` is the time on the clocks, `remaining` estimate minus worked;
an action group counts its subtree); without a value the default columns,
and a table perspective brings its own.

`--quadrants` adds the quadrant of the
[Eisenhower matrix](concepts.md#eisenhower-matrix) to each task: `do`,
`schedule`, `delegate`, `drop` or `unsorted`, by the settings of the
account; with `--format json` as the field `quadrant`. A perspective that
is a matrix or groups by quadrant shows it by itself, with its own
settings.

`--format md` prints the tasks as a Markdown task list, `--format org` as
Org headings the way `samu export-org` writes a task; a subtask whose
parent is listed goes below it. Both take every filter of `samu list`
and are what the web UI's export writes:

```sh
samu list --perspective "This week" --format org > week.org
samu list --project Garden --all --format md
```

`--full` adds each task's note, comments and attachments below it.
`samu show <id> --format md|org` writes one task with everything below
it, or a project with its tasks, in the same full form; `--all` brings
the completed and dropped ones too:

```sh
samu show 4f2a91c3 --format md
samu list --project Garden --format org --full > garden.org
```

Any other command, `--bare` and a block perspective refuse them (exit
code 2).

A block perspective prints a heading before each block (`▸ Title (n)`), in
tsv the heading as the first column, in json the blocks with their tasks.
Each argument of `samu perspective blocks` is one block: `:today`,
`:inbox` or `:flagged`, `:note #Project` or `:note <id>` for the note of
a project or task, the name of a plain perspective, or else a search of
the block's own; ` | Heading` gives it a heading. A note block prints its
heading without a count and the note as written, indented; json carries
it as `note`, tsv has no row for it. `--available`, `--remaining` or
`--all` hold for every block in place of its own filter, for this call;
`--remaining` is refused elsewhere, where it is the default.

## Changing

```sh
samu edit 4f2a91c3 "@errand !A d:mon // ask for the price"
samu set 4f2a91c3 title "Call the tiler again"
samu set 4f2a91c3 flagged true          # values are JSON, else a string
samu set 4f2a91c3 properties.jira ABC-1
samu unset 4f2a91c3 due
samu done 4f2a91c3
samu drop 4f2a91c3 --note "no longer needed"
samu done 7c01e2b4 --children close     # a group: complete its open tasks along
samu done 7c01e2b4 --children lift      # or move them one level up
samu state 4f2a91c3 Waiting            # a state of its workflow, by title or key
samu state 4f2a91c3 --next
samu block 4f2a91c3 9e01d2aa            # wait until 9e01d2aa is done
samu unblock 4f2a91c3 9e01d2aa
samu remind 4f2a91c3 --before 1d        # a day before due
samu remind 4f2a91c3 --at 2026-11-20T08:30
samu remind 4f2a91c3 --daily 20:00      # every day; a habit only while open
samu reminders
samu delete 4f2a91c3 --dry-run          # count what would go
```

`samu done` and `samu drop` on a task with open tasks below change nothing
and exit 7, listing them: `--children close` closes them along,
`--children lift` moves the open direct children one level up, right after
the task. `samu bulk done` asks the same only for open tasks that are not
picked too.

`samu delete` on a project moves its tasks to the inbox; `--tasks delete`
deletes them along with it, `--tasks <project>` moves them there.

### Checklists

```sh
samu checklist add 4f2a91c3 "milk"          # one item
printf -- '- [ ] bread\n- [x] butter\n' | samu checklist add 4f2a91c3 -
samu checklist list 4f2a91c3                # place, mark, text
samu checklist check 5b7e01d4               # an item, by its id
samu checklist uncheck 5b7e01d4
samu checklist edit 5b7e01d4 "oat milk"
samu checklist move 5b7e01d4 1              # to place 1
samu checklist rm 5b7e01d4
samu checklist to-subtask 5b7e01d4          # the item becomes a subtask
samu checklist from-subtask 9e01d2aa        # a plain subtask becomes an item
samu checklist to-subtasks 4f2a91c3         # the whole list
samu checklist from-subtasks 4f2a91c3       # every plain subtask
```

`add` reads one item per line, from the argument or from stdin with `-`;
the markers of an Org or Markdown list are dropped and `[x]` ticks the
item. `from-subtask` refuses a subtask with a note, dates, tags or the
like and says why; `from-subtasks` converts the plain ones and names the
others on stderr. `samu show --full` carries the list.

### Many at once

```sh
samu list --tag phone --format tsv | samu bulk done -
samu bulk move --to Bathroom 4f2a91c3 9e01d2aa
samu bulk date due tomorrow -          # ids from stdin
```

`samu bulk` takes `done`, `drop`, `reopen`, `flag`, `unflag`, `move`,
`tag`, `state`, `date` and `delete`. `samu bulk date` sets `defer`, `due`
or `planned` with the date words of quick capture, optionally followed by
a time in the account's zone: `fri`, `2026-11-25`, `"tomorrow 14:30"`;
`none` clears it. Without a time the date stays a whole day.

### Places and tags

```sh
samu folder add Home
samu project add Bathroom --folder Home
samu project from-task 4f2a91c3        # a task with its children becomes a project
samu tag add Place/Office              # Office under Place
samu tag add Status --exclusive --default-workflow  # a workflow; its children are states
samu tag add Status/Waiting --key w    # --ask-note asks for a note on entry
samu tag set Status/Waiting --status on-hold --ask-note true
samu tag set Development --exclusive true --default-workflow true
samu tag list
samu review Bathroom                   # mark reviewed: a project, folder or tag
samu set 2b850a11 review_interval P1M  # a folder or tag, by id, comes up monthly
```

`rename`, `move` and `delete` work on folders, projects and tags as
`--help` shows.

`samu tag set` changes a tag afterwards: `--exclusive` makes it a
workflow or takes that back (refused while a project uses it),
`--default-workflow` makes it the workflow of projects that name none
(the one before stops being it), `--status active|on-hold|dropped`, and
for a state `--key` (`none` takes it off) and `--ask-note`. A workflow
and its states have the same fields, so the command says on stderr which
of them it changed.

`samu project from-task` turns a task into a project: the project takes
its title, note, dates, flag and tags, and its direct children become the
project's top tasks. The task itself stays, with its comments, clocks,
links and properties, as the last task in the project, its title prefixed
with `Notizen: ` (`--prefix`, or `--keep-title`). A task with the property
`source` keeps its title, since a sync writes it. `--folder` picks the
folder, else the one of the task's project; `--dry-run` writes nothing.

## Comments and files

```sh
samu comment 4f2a91c3 "Called, back on Monday"
echo "longer text" | samu comment 4f2a91c3 -
samu comments 4f2a91c3
samu attach 4f2a91c3 photo.jpg
samu attachments 4f2a91c3
samu blob get <sha256> > file
samu attach 4f2a91c3 memo.m4a --transcribe
samu transcribe 9c1d77e0
samu attach 9c1d77e0 plan.excalidraw.svg --replace
```

`--transcribe` asks for the transcript of an audio file together with the
attachment; `samu transcribe` asks for one that is already there, by the
attachment's id. Both need a server with a
[transcript service](self-hosting.md#transcripts). The text is made in the
background and shows in `samu attachments` (`transcript`,
`transcript_state`).

`--replace` puts the file under an attachment that is there instead of
making one; the id is then the attachment's. Only a
[drawing](self-hosting.md#drawings) (a name ending in `.excalidraw.svg`
or `.drawio.svg`) gets a new file; every other attachment keeps its
own. `samu session --format json` names the server's editors as
`draw_editor`, for sketches, and `diagram_editor`, for diagrams.

```sh
samu handover 4f2a91c3
samu handover service set https://notes.example.org/handover
```

`samu handover` sends a task with the tasks below it, or a project, as a
note to the account's [note service](handover.md): note, comments and the
attachments' files in one request. `--all` takes completed and dropped
tasks along; `samu handover service` shows, sets and removes the service.

Comments are Org or Markdown; `samu render` shows how a text is read.

## Time

```sh
samu clock in 4f2a91c3
samu clock status
samu clock out
samu clock add 4f2a91c3 "yesterday 2h"
samu clock list 4f2a91c3
samu clock set 7c01 --start 2026-11-09T08:30 --note "call"
samu report --days 7 --by project
samu report --q "#Bathroom" --part time
samu report --days 7 --part timeboxes   # each box: planned, clocked, outside
```

`clock set` changes a clock's start, end or note; `--running` lets a
stopped one run again. In the web, click a clock in the inspector's
“Time” section.

`samu clock in` says on stderr when a closed
[timebox](concepts.md#timeboxes) of the task opens next. Without
`--part` the report has the timeboxes when there are any.

The report counts your own work; `--q "author:agent"` shows the agents'
work, `author:all` everyone's (the German `autor:agent`, `autor:alle`
work as well).

## Calendars

```sh
samu calendar discover https://dav.example.org --username alice --password-stdin --add
samu calendar add Holidays --url https://example.org/holidays.ics
samu calendar discover --from Personal --add Work      # more calendars on the same server
samu calendar import Personal export.ics
samu calendar list
samu calendar refresh <id>
samu appointments --from 2026-11-16 --to 2026-11-22
samu appointment add Dentist --start 2026-11-20T10:00 --end 2026-11-20T11:00 --calendar Personal
```

`--from` takes user and password from a CalDAV calendar already there;
they stay on the server. `samu calendar import` sends each event of the
file to the calendar's server as it is, replaces one with the same UID,
and reports what was left out or failed on stderr (exit 1 when anything
failed). Fetching calendars needs a secret key on the server (see
[Self-hosting](self-hosting.md#the-secret-key)).

```sh
samu alarms                                  # reminders of the next 24 hours
samu alarms --to 2026-11-22 --no-tasks       # only appointments, up to that day
samu alarms --no-timeboxes                   # without the ends of timeboxes
```

## Scopes, perspectives, settings

```sh
samu scope add --only Work Work      # only what the folder Work covers; --except for the rest
samu scope use Work                    # on this device
samu scope use auto                    # follow the scopes' schedules
samu scope use --none
samu focus Garden                      # every view here narrowed to a folder, project or tag
samu focus                             # prints the focus
samu list --no-focus                   # around it once; --focus tag:phone for another
samu focus --widen
samu scope schedule Work "mo-fr 08:00-17:00"
samu timebox add Vibecoding --window "mo-fr 17:00-19:00" --color teal --hide @vibecoding
samu timebox set Vibecoding --window "mo-fr 17:00-19:00" --window "sa 10:00-12:00" --hide off
samu timebox set Vibecoding --search "@vibecoding #Prototype"   # the whole search
samu timebox list                      # the templates; --blocks adds the blocks
samu timebox add Letters --at "2026-12-09 08:00-09:30"   # a block on one day, no rule
samu timebox set <block-id> --at "2026-12-09 10:00-11:00"
samu timebox move Vibecoding 2026-12-08 --at "2026-12-08 19:00-21:00"   # that day only
samu timebox skip Vibecoding 2026-12-10   # delete the stand-in to have it back
samu timebox occurrences --from 2026-12-07 --to 2026-12-13
samu list --timebox Vibecoding         # its tasks, also while it hides them
samu timebox delete Vibecoding
samu set <id> own_scope Work           # a folder, project or tag only in Work
samu unset <id> own_scope              # everywhere again
samu perspective add "Quick calls" '@phone ~<15m'
samu perspective view "Quick calls" table --columns state,due,estimate,worked
samu perspective add Sort --matrix '#Bathroom'   # shows as an Eisenhower matrix
samu perspective view "Quick calls" matrix       # list, board, table or matrix
samu perspective arrange "Quick calls" --group quadrant
samu perspective matrix Sort                     # its own matrix settings; empty is the account's
samu perspective matrix Sort --important A --urgent-tag today --flag on
samu perspective matrix Sort --flag account      # that one as in the account again; --clear all three
samu perspective add Morning --blocks :today "Quick calls | At the desk" "@office is:waiting" :flagged
samu perspective blocks Morning                  # prints its blocks, a line each; --clear makes it plain
samu perspective detach Morning 2                # block 2 becomes a copy of its perspective's search
samu perspective extract Morning 3 Waiting       # block 3's search becomes the perspective Waiting
samu perspective dedupe Morning off              # a task in every block that shows it
samu settings                          # the account's settings
samu settings set remind-time 08:00
samu settings set due-soon P3D
samu settings set matrix-important A   # A or B: from which priority on a task is important
samu settings set matrix-urgent-tag today   # a tag by name or path, or none
samu settings set matrix-flag on       # a flagged task is urgent
samu settings set location 52.52,13.40   # latitude,longitude for daylight; none removes it
samu sun --from 2026-12-21 --to 2026-12-27   # dawn, sunrise, sunset, dusk per day
```

`samu list` leaves out what a closed timebox hides and says on stderr
how many of those are due; with `--search`, `--query` or `--timebox` it
lists them too.

## Habits

`samu habit` makes, enters and shows [habits](habits.md).

## Live and raw

```sh
samu events                    # one line per change, as it happens
samu changes --after 0         # what changed after a change number
samu apply changes.json        # send raw changes; see API
```

## Import and export

```sh
samu import org ~/org --dry-run        # the open tasks of an Org agenda directory
samu import org ~/org
samu export ~/samu-export --org        # the account as JSON files, and samu.org
samu export-org ~/samu-export          # samu.org again from the directory alone
```

The import can run again: what an earlier run brought in stays as it is.
The export is described under
[Self-hosting](self-hosting.md#export-and-restore).

## Hooks

`samu hook add | list | secret | remove | send` manage webhooks that an
outside sender delivers to; see [Capture from the Index ring](ring.md).

## Opening links

`samu open <id> <key>` opens a property's value with this device's command
from `[open]`, else `xdg-open`. `samu open-uri` handles `samu:<id>` and
`samu-open:` addresses from the browser; `make install` registers it.

## zsh completion

```sh
source <(COMPLETE=zsh samu)      # in ~/.zshrc, after compinit
```

It completes commands, options, task ids with titles, states, and inside
`samu add` the `@tags`, `#projects`, dates, estimates and repetitions,
live from the server.
