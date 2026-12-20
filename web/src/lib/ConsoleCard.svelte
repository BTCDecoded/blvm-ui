<script lang="ts">
  import { diagnosticsDownloadUrl, fetchConsoleRelease, patchSettings, updateConsole } from "./api";
  import Icon from "./Icon.svelte";
  import { ui } from "./status.svelte";
  import type { ConsoleReleaseInfo } from "./types";

  let err = $state("");
  let busy = $state(false);
  let checking = $state(false);
  let updating = $state(false);
  let rel = $state<ConsoleReleaseInfo | null>(null);
  let relErr = $state("");
  let updateMsg = $state("");
  const on = $derived(ui.snap.show_logs === true);

  async function flip() {
    if (busy) return;
    busy = true;
    err = "";
    try {
      const saved = await patchSettings({ show_logs: !on });
      ui.snap = { ...ui.snap, show_logs: saved.show_logs === true };
    } catch (e) {
      err = e instanceof Error ? e.message : "Could not save that setting.";
    } finally {
      busy = false;
    }
  }

  async function checkUpdates() {
    if (checking) return;
    checking = true;
    relErr = "";
    updateMsg = "";
    try {
      rel = await fetchConsoleRelease(true);
    } catch (e) {
      relErr = e instanceof Error ? e.message : "Could not check for console updates.";
    } finally {
      checking = false;
    }
  }

  async function applyUpdate() {
    if (updating || !rel?.latest) return;
    updating = true;
    relErr = "";
    updateMsg = "";
    try {
      const res = await updateConsole(rel.latest);
      if (!res.ok) {
        relErr = res.error || "Console update failed.";
      } else {
        updateMsg = res.message || `Updated Commons Node to ${res.tag}. Restart the console to use the new version.`;
      }
    } catch (e) {
      relErr = e instanceof Error ? e.message : "Console update failed.";
    } finally {
      updating = false;
    }
  }
</script>

<article class="panel ui-card">
  <div class="ui-head">
    <h2 class="ui-title"><Icon name="settings" class="h-5 w-5 text-muted" /> Console</h2>
  </div>
  <div class="opt">
    <span>Show the Logs page</span>
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label="Show the Logs page"
      class="ui-switch"
      disabled={busy}
      onclick={flip}
    ></button>
  </div>
  <p class="ui-note opt-help">Shows the node's raw log output. Off by default.</p>
  {#if err}<p class="ui-note ui-bad">{err}</p>{/if}

  <div class="tools">
    <a class="ui-btn-ghost" href={diagnosticsDownloadUrl()} download="blvm-ui-diagnostics.json">
      Download diagnostics
    </a>
    <button type="button" class="ui-btn-ghost" disabled={checking} onclick={checkUpdates}>
      {checking ? "Checking…" : "Check for console updates"}
    </button>
  </div>
  <p class="ui-note opt-help">
    Diagnostics export redacted settings, node status, and the last 200 log lines (no passwords).
  </p>
  {#if rel}
    {#if rel.update_available && rel.latest}
      <p class="ui-note ui-warn">
        Commons Node {rel.latest} is available (running {rel.current}).
        {#if rel.notes_url}
          <a class="underline" href={rel.notes_url} target="_blank" rel="noreferrer">Release notes</a>
        {/if}
      </p>
      {#if rel.can_self_update}
        <div class="mt-2">
          <button type="button" class="ui-btn" disabled={updating} onclick={applyUpdate}>
            {updating ? "Downloading & verifying…" : `Update console to ${rel.latest}`}
          </button>
        </div>
      {:else if rel.self_update_reason}
        <p class="ui-note">{rel.self_update_reason}</p>
      {/if}
    {:else if rel.offline}
      <p class="ui-note">Could not reach GitHub right now ({rel.error || "offline"}).</p>
    {:else}
      <p class="ui-note">Commons Node {rel.current} is up to date.</p>
    {/if}
  {/if}
  {#if updateMsg}<p class="ui-note text-good">{updateMsg}</p>{/if}
  {#if relErr}<p class="ui-note ui-bad">{relErr}</p>{/if}
</article>

<style>
  .opt {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.55rem 0;
    font-size: 0.95rem;
    color: var(--color-muted);
  }
  .opt-help {
    margin: 0 0 0.35rem;
    font-size: 0.85rem;
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 0.85rem;
    padding-top: 0.85rem;
    border-top: 1px solid var(--color-line);
  }
</style>
