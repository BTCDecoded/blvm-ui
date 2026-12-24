<script lang="ts">
  import { onMount } from "svelte";
  import { getSettings, patchSettings } from "./api";
  import Icon from "./Icon.svelte";
  import { ui } from "./status.svelte";

  const running = $derived(ui.snap.managed?.process.state === "running");
  let dbcache = $state("");
  let mempool = $state("");
  let rustLog = $state("");
  let busy = $state(false);
  let msg = $state("");
  let err = $state("");

  onMount(async () => {
    try {
      const s = await getSettings();
      dbcache = s.dbcache_mb != null ? String(s.dbcache_mb) : "";
      mempool = s.max_mempool_mb != null ? String(s.max_mempool_mb) : "";
      rustLog = s.child_env?.RUST_LOG ?? "";
    } catch {
      err = "Could not read the current settings.";
    }
  });

  function parseMb(raw: string, name: string): number | null {
    const t = raw.trim();
    if (t === "") return null;
    const n = Number(t);
    if (!Number.isInteger(n) || n < 1) throw new Error(`${name} must be a whole number of MiB.`);
    return n;
  }

  async function save(e: Event) {
    e.preventDefault();
    if (busy) return;
    busy = true;
    err = "";
    msg = "";
    try {
      const s = await getSettings();
      const env = { ...(s.child_env ?? {}) };
      if (rustLog.trim()) env.RUST_LOG = rustLog.trim();
      else delete env.RUST_LOG;
      await patchSettings({
        dbcache_mb: parseMb(dbcache, "dbcache_mb"),
        max_mempool_mb: parseMb(mempool, "max_mempool_mb"),
        child_env: env,
      });
      msg = running ? "Saved. Restart pending: applies the next time the node starts." : "Saved for the next start.";
    } catch (e2) {
      err = e2 instanceof Error ? e2.message : "Could not save.";
    } finally {
      busy = false;
    }
  }
</script>

<article class="panel ui-card">
  <div class="ui-head">
    <h2 class="ui-title"><Icon name="settings" class="h-5 w-5 text-muted" /> Advanced</h2>
  </div>
  <p class="ui-lead">Database cache, mempool size, and node log filter. Empty keeps the node default. Changes apply at the next start.</p>
  <form class="mt-4" onsubmit={save}>
    <label class="ui-label" for="dbcache">dbcache_mb</label>
    <input id="dbcache" class="ui-input" bind:value={dbcache} placeholder="node default" />
    <label class="ui-label mt-3" for="mempool">max_mempool_mb</label>
    <input id="mempool" class="ui-input" bind:value={mempool} placeholder="node default" />
    <label class="ui-label mt-3" for="rustlog">RUST_LOG</label>
    <input id="rustlog" class="ui-input font-mono" bind:value={rustLog} placeholder="info" />
    <div class="mt-3">
      <button type="submit" class="ui-btn" disabled={busy}>{busy ? "Saving…" : "Save"}</button>
    </div>
  </form>
  {#if msg}<p class="ui-note mt-3">{msg}</p>{/if}
  {#if err}<p class="ui-note ui-bad mt-3">{err}</p>{/if}
</article>
