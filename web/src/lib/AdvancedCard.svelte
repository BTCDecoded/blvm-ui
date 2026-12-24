<script lang="ts">
  import { onMount } from "svelte";
  import { getSettings, patchSettings } from "./api";
  import Icon from "./Icon.svelte";
  import { ui } from "./status.svelte";

  const running = $derived(ui.snap.managed?.process.state === "running");
  let dbcache = $state<string | number | null>("");
  let mempool = $state<string | number | null>("");
  let rustLog = $state("");
  let savedDbcache = $state("");
  let savedMempool = $state("");
  let savedRustLog = $state("");
  let loaded = $state(false);
  let busy = $state(false);
  let msg = $state("");
  let err = $state("");

  const dirty = $derived(
    String(dbcache ?? "").trim() !== savedDbcache ||
      String(mempool ?? "").trim() !== savedMempool ||
      rustLog.trim() !== savedRustLog,
  );

  onMount(async () => {
    try {
      const s = await getSettings();
      dbcache = s.dbcache_mb != null ? String(s.dbcache_mb) : "";
      mempool = s.max_mempool_mb != null ? String(s.max_mempool_mb) : "";
      rustLog = s.child_env?.RUST_LOG ?? "";
      savedDbcache = dbcache;
      savedMempool = mempool;
      savedRustLog = rustLog;
    } catch {
      err = "Could not read the current settings.";
    } finally {
      loaded = true;
    }
  });

  function parseMb(raw: string | number | null, name: string): number | null {
    const t = String(raw ?? "").trim();
    if (t === "") return null;
    const n = Number(t);
    if (!Number.isInteger(n) || n < 1 || n > 1_048_576) {
      throw new Error(`${name} must be a whole number of MiB (1 to 1,048,576).`);
    }
    return n;
  }

  async function save(e: Event) {
    e.preventDefault();
    if (busy || !loaded) return;
    busy = true;
    err = "";
    msg = "";
    try {
      const s = await getSettings();
      const env = { ...(s.child_env ?? {}) };
      if (rustLog.trim()) env.RUST_LOG = rustLog.trim();
      else delete env.RUST_LOG;
      const saved = await patchSettings({
        dbcache_mb: parseMb(dbcache, "dbcache_mb"),
        max_mempool_mb: parseMb(mempool, "max_mempool_mb"),
        child_env: env,
      });
      dbcache = saved.dbcache_mb != null ? String(saved.dbcache_mb) : "";
      mempool = saved.max_mempool_mb != null ? String(saved.max_mempool_mb) : "";
      rustLog = saved.child_env?.RUST_LOG ?? "";
      savedDbcache = dbcache;
      savedMempool = mempool;
      savedRustLog = rustLog;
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
    {#if running}<span class="ui-chip">Applies on restart</span>{/if}
  </div>
  <p class="ui-lead">Database cache, mempool size, and node log filter. Empty keeps the node default. Changes apply at the next start.</p>
  <form class="mt-4" onsubmit={save}>
    <label class="ui-label" for="dbcache">dbcache_mb</label>
    <input
      id="dbcache"
      type="number"
      min="1"
      max="1048576"
      step="1"
      inputmode="numeric"
      class="ui-input font-mono"
      bind:value={dbcache}
      disabled={busy || !loaded}
      placeholder="node default"
    />
    <label class="ui-label mt-3" for="mempool">max_mempool_mb</label>
    <input
      id="mempool"
      type="number"
      min="1"
      max="1048576"
      step="1"
      inputmode="numeric"
      class="ui-input font-mono"
      bind:value={mempool}
      disabled={busy || !loaded}
      placeholder="node default"
    />
    <label class="ui-label mt-3" for="rustlog">RUST_LOG</label>
    <input id="rustlog" class="ui-input font-mono" bind:value={rustLog} disabled={busy || !loaded} placeholder="info" spellcheck="false" />
    <div class="mt-3">
      <button type="submit" class="ui-btn" disabled={busy || !loaded || !dirty}>{busy ? "Saving…" : "Save"}</button>
    </div>
  </form>
  {#if msg}<p class="ui-note mt-3" role="status">{msg}</p>{/if}
  {#if err}<p class="ui-note ui-bad mt-3" role="alert">{err}</p>{/if}
</article>
