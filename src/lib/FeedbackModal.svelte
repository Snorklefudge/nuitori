<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { getVersion } from "@tauri-apps/api/app";
  import { t } from "./i18n.ts";
  import Modal from "./Modal.svelte";
  import Dropdown from "./Dropdown.svelte";
  // Opinia / zgłoszenie: gotowe zgłoszenie na GitHubie (tytuł, treść, wersja, system, maszyna) — użytkownik tylko klika „Submit”.
  let { machine, showFeedback = $bindable() }: { machine: string; showFeedback: boolean } = $props();
  const KINDS = [
    { value: "bug", label: t("Coś nie działa") },
    { value: "idea", label: t("Pomysł / czego brakuje") },
    { value: "note", label: t("Ogólna opinia") },
  ];
  let kind = $state("bug");
  let title = $state("");
  let text = $state("");
  const close = () => (showFeedback = false);
  async function send() {
    const ver = await getVersion().catch(() => "?");
    const head = { bug: "[Bug]", idea: "[Idea]", note: "[Feedback]" }[kind];
    const body = `${text}\n\n---\nNuitori ${ver} · ${navigator.userAgent.match(/Windows NT [\d.]+|Mac OS X [\d_]+|Linux/)?.[0] ?? "?"} · ${machine}`;
    await invoke("open_link", { which: "feedback", title: `${head} ${title || text.split("\n")[0].slice(0, 60)}`, body });
    close();
  }
</script>

<Modal title={t("Wyślij opinię")} onclose={close} width={480}>
  <div class="dim">{t("Każda uwaga pomaga — też „nie rozumiem, jak to zrobić”.")}</div>
  <div class="row-inline">
    <button class="primary" onclick={() => (invoke("open_link", { which: "form" }), close())}>{t("Formularz (bez konta)")}</button>
    <span class="dim small">{t("albo zgłoszenie na GitHubie poniżej (darmowe konto, można dołączyć pliki)")}</span>
  </div>
  <div class="field"><span class="dim">{t("Rodzaj")}</span><Dropdown bind:value={kind} options={KINDS} /></div>
  <input placeholder={t("Tytuł (krótko)")} bind:value={title} />
  <textarea rows="7" placeholder={kind === "bug" ? t("Co się działo, co poszło nie tak, czego się spodziewać? Jeśli możesz, dołącz plik .nui albo zrzut ekranu na GitHubie.") : t("Napisz, co myślisz…")} bind:value={text}></textarea>
  <div class="dim small">{t("Do zgłoszenia dopiszemy wersję programu, system i maszynę — nic więcej.")}</div>
  <div class="row-inline" style="justify-content:flex-end">
    <button disabled={!text.trim()} onclick={send}>{t("Otwórz zgłoszenie na GitHubie")}</button>
    <button class="flat" onclick={close}>{t("Anuluj")}</button>
  </div>
</Modal>

<style>
  textarea {
    width: 100%;
    resize: vertical;
    font: inherit;
    color: var(--text);
    background: var(--widget);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 6px;
    box-sizing: border-box;
  }
</style>
