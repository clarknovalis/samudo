# samudo documentation

How to run and use samudo. The reasons behind the design are in
[Architecture](architecture.md). These pages are also published, in
English and German, at <https://docs.samudo.de>; what samudo is and what
it looks like is on <https://samudo.de>, and it can be tried in the
[demo](https://demo.samudo.de).

## Start here

1. [Concepts](concepts.md): inbox, projects, availability, scopes,
   perspectives, the model in one page.
2. [Quick capture](quick-capture.md): one line makes a task.
3. [Search language](search.md): chips and free text, for search, scopes
   and perspectives.

## Clients

- [Web UI](web.md)
- [Android app](android.md): install from GitHub Releases or Obtainium
- [Command line](cli.md)
- [Emacs](emacs.md)
- [Desktop widget](desktop-widget.md) for DankMaterialShell

## Features

- [Habits](habits.md): goals entered day by day, with streak and rate.
- [Handing over as a note](handover.md): a task with its comments and
  files to a note service of your choice, in one request.
- [Capture from the Index ring](ring.md): webhook, and offline through
  Tasker and the app.

## Running

- [Self-hosting](self-hosting.md): Docker Compose, accounts, backup,
  export and restore.
- [Profiles](profiles.md): several accounts on one computer, offline
  through a local replica, or an account that stays on the computer.

## Developing

- [Architecture](architecture.md): crates, data flow, rules.
- [HTTP API](api.md): sign-in, reading, changes, live events.
- [Watches](watch.md): the contract the Android app answers to an
  adapter app for a watch.
- Building the app: [`android/README.md`](../android/README.md); the web
  UI's internals: [`web/README.md`](../web/README.md) (both German).

- [Decision records](adr/README.md): why the design is as it is.

## Project

- [Roadmap](roadmap.md): what is being worked on and what may come
  next, without dates.
