// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// Handing a task or project over as a note (ADR 0153): the entry in the
// context menu, and the account's note service in the settings. The
// server puts the note together and sends it; the page only asks.

import { api } from "./api.js";
import { el } from "./dom.js";
import { handedOver } from "./handovertext.js";
import { info } from "./message.js";
import { state, update } from "./state.js";
import { tr } from "./i18n.js";

// Whether the account has a note service, as the session says (§8).
export const canHandOver = () => state.session?.handover === true;

let sending = false;

export async function handOver(id, all = false) {
  if (sending) return;
  sending = true;
  update({ message: info(tr("Wird übergeben …")) });
  try {
    const answer = await api.handOver(id, all);
    update({ message: info(handedOver(answer)) });
  } catch (error) {
    update({ message: `${tr("Nicht übergeben:")} ${error.message}` });
  } finally {
    sending = false;
  }
}

// The service as the pane shows it: undefined until asked, null for none.
let service;
let form = { url: "", format: "org", token: "", busy: false, note: null };

function taken(found) {
  service = found;
  form = { url: found?.url ?? "", format: found?.format ?? "org", token: "", busy: false, note: form.note };
  if (state.session) state.session.handover = found !== null;
}

async function load() {
  try {
    // null: the account has none.
    taken(await api.handoverService());
  } catch (error) {
    // 403: not this session's to see.
    taken(null);
    form.note = error.message;
  }
  update({});
}

async function save() {
  form = { ...form, busy: true, note: null };
  update({});
  try {
    const body = { url: form.url.trim(), format: form.format };
    // An empty field keeps the token that is stored.
    if (form.token) body.token = form.token;
    taken(await api.setHandoverService(body));
    form.note = tr("Gespeichert.");
  } catch (error) {
    form = { ...form, busy: false, note: error.message };
  }
  update({});
}

async function remove() {
  form = { ...form, busy: true, note: null };
  update({});
  try {
    await api.removeHandoverService();
    taken(null);
    form.note = tr("Entfernt.");
  } catch (error) {
    form = { ...form, busy: false, note: error.message };
  }
  update({});
}

export function handoverPane() {
  if (service === undefined) {
    service = null;
    load();
  }
  const set = (patch) => {
    form = { ...form, ...patch };
  };
  return el("div", { class: "export-settings handover-settings" }, [
    el("h3", { text: tr("Notizdienst") }),
    el("p", {
      class: "quiet",
      text: tr("Eine Aufgabe oder ein Projekt geht samt Notiz, Kommentaren und Anhängen als Notiz an diese Adresse (Kontextmenü: „Als Notiz übergeben“). Die Aufgabe bleibt, wie sie ist."),
    }),
    el("label", { class: "field", for: "handover-url", text: tr("Adresse") }),
    el("input", {
      id: "handover-url",
      type: "url",
      value: form.url,
      oninput: (e) => set({ url: e.target.value }),
    }),
    el("label", { class: "field", for: "handover-format", text: tr("Format") }),
    el(
      "select",
      { id: "handover-format", onchange: (e) => set({ format: e.target.value }) },
      [
        el("option", { value: "org", text: "Org", selected: form.format === "org" }),
        el("option", { value: "markdown", text: "Markdown", selected: form.format === "markdown" }),
      ],
    ),
    el("label", { class: "field", for: "handover-token", text: tr("Token") }),
    el("input", {
      id: "handover-token",
      type: "password",
      autocomplete: "off",
      placeholder: service?.has_token ? tr("gesetzt; leer lassen, um es zu behalten") : tr("keins"),
      value: form.token,
      oninput: (e) => set({ token: e.target.value }),
    }),
    el("div", { class: "row" }, [
      el("button", { type: "button", class: "primary", disabled: form.busy, text: tr("Speichern"), onclick: save }),
      service ? el("button", { type: "button", disabled: form.busy, text: tr("Entfernen"), onclick: remove }) : null,
    ]),
    form.note ? el("p", { class: "quiet", text: form.note }) : null,
    el("p", {
      class: "quiet",
      text: tr("Was der Dienst annehmen muss, steht in der Dokumentation unter „Handing over as a note“. Auf der Kommandozeile: `samu handover service set <Adresse>`."),
    }),
  ]);
}
