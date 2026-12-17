<script lang="ts">
  import { onMount } from "svelte";
  import { fetchMining, moduleAction, reloadMiningModule } from "./api";
  import { fmt } from "./format";
  import Icon from "./Icon.svelte";
  import Light from "./Light.svelte";
  import { chainLabel } from "./networks";
  import { setPage } from "./status.svelte";
  import type { MiningStatus } from "./types";

  let data = $state<MiningStatus | null>(null);
  let err = $state("");
  let msg = $state("");
  let busyMod = $state<string | null>(null);

  function fmtHashrate(h: number | null | undefined): string {
    if (h == null || !Number.isFinite(h) || h <= 0) return "—";
    const units = ["H/s", "kH/s", "MH/s", "GH/s", "TH/s", "PH/s", "EH/s", "ZH/s"];
    let v = h;
    let i = 0;
    while (v >= 1000 && i < units.length - 1) {
      v /= 1000;
      i++;
    }
    return `${v >= 100 ? v.toFixed(0) : v >= 10 ? v.toFixed(1) : v.toFixed(2)} ${units[i]}`;
  }

  function fmtDiff(d: number | null | undefined): string {
    if (d == null || !Number.isFinite(d)) return "—";
    if (d >= 1e12) return `${(d / 1e12).toFixed(2)} T`;
    if (d >= 1e9) return `${(d / 1e9).toFixed(2)} G`;
    if (d >= 1e6) return `${(d / 1e6).toFixed(2)} M`;
    return fmt(Math.round(d));
  }

  async function poll() {
    try {
      data = await fetchMining();
      err = "";
    } catch (e) {
      err = e instanceof Error ? e.message : "Could not read mining status.";
    }
  }

  async function reload(name: string) {
    busyMod = name;
    msg = "";
    err = "";
    try {
      await reloadMiningModule(name);
      msg = `Reloaded ${name}.`;
      await poll();
    } catch (e) {
      err = e instanceof Error ? e.message : `Could not reload ${name}.`;
    } finally {
      busyMod = null;
    }
  }

  async function toggle(name: string, enabled: boolean) {
    busyMod = name;
    msg = "";
    err = "";
    try {
      await moduleAction(enabled ? "disable" : "enable", name);
      msg = `${name} ${enabled ? "disabled" : "enabled"}.`;
      await poll();
    } catch (e) {
      err = e instanceof Error ? e.message : `Could not update ${name}.`;
    } finally {
      busyMod = null;
    }
  }

  onMount(() => {
    void poll();
    const id = setInterval(poll, 5000);
    return () => clearInterval(id);
  });

  const anyLoaded = $derived((data?.modules ?? []).some((m) => m.loaded));
  const poolEntries = $derived(
    data?.commons_pool && typeof data.commons_pool === "object"
      ? Object.entries(data.commons_pool).filter(([, v]) => v !== null && typeof v !== "object")
      : [],
  );
</script>

<section class="ui-page">
  <article class="panel ui-card">
    <div class="ui-head">
      <h2 class="ui-title"><Icon name="mining" class="h-5 w-5 text-muted" /> Mining</h2>
      <span class="ui-chip">
        <Light health={data?.connected ? (anyLoaded ? "good" : "heal") : "dead"} />
        {#if !data}
          Loading…
        {:else if !data.connected}
          Node offline
        {:else if anyLoaded}
          Active
        {:else}
          Standby
        {/if}
      </span>
    </div>

    <div class="stats-grid">
      <div class="stat">
        <span class="ui-label">Network Hashrate</span>
        <strong>{fmtHashrate(data?.network_hashps)}</strong>
      </div>
      <div class="stat">
        <span class="ui-label">Difficulty</span>
        <strong>{fmtDiff(data?.difficulty)}</strong>
      </div>
      <div class="stat">
        <span class="ui-label">Tip Height</span>
        <strong>{data?.blocks != null ? fmt(data.blocks) : "—"}</strong>
      </div>
      <div class="stat">
        <span class="ui-label">Mempool Tx</span>
        <strong>{data?.pooled_tx != null ? fmt(data.pooled_tx) : "—"}</strong>
      </div>
    </div>
    {#if data?.chain}
      <p class="ui-note mt-3">Chain: {chainLabel(data.chain)}</p>
    {/if}
    {#if msg}<p class="ui-note mt-2">{msg}</p>{/if}
    {#if err}<p class="ui-note ui-bad mt-2" role="alert">{err}</p>{/if}
  </article>

  <div class="mining-grid">
    {#each data?.modules ?? [] as mod (mod.name)}
      <article class="panel ui-card">
        <div class="ui-head">
          <h3 class="ui-title"><Icon name="bolt" class="h-5 w-5 text-muted" /> {mod.title}</h3>
          <span class="ui-chip">
            <Light health={mod.loaded ? "good" : mod.enabled ? "heal" : "dead"} />
            {mod.loaded ? "Loaded" : mod.installed ? (mod.enabled ? "Enabled (not loaded)" : "Off") : "Not installed"}
          </span>
        </div>
        <p class="ui-lead">{mod.description}</p>
        {#if mod.ports.length > 0}
          <p class="ui-note mt-2 font-mono">Ports: {mod.ports.join(", ")}</p>
        {/if}
        <div class="mt-4 flex flex-wrap gap-2">
          {#if mod.installed}
            <button
              type="button"
              class="ui-btn-ghost"
              disabled={busyMod === mod.name}
              onclick={() => toggle(mod.name, mod.enabled)}
            >
              {mod.enabled ? "Turn off" : "Turn on"}
            </button>
            {#if mod.loaded}
              <button
                type="button"
                class="ui-btn"
                disabled={busyMod === mod.name}
                onclick={() => reload(mod.name)}
              >
                {busyMod === mod.name ? "Reloading…" : "Reload"}
              </button>
            {/if}
          {:else}
            <button type="button" class="ui-btn-ghost" onclick={() => setPage("settings")}>
              Install in Settings → Modules
            </button>
          {/if}
        </div>
      </article>
    {/each}
  </div>

  {#if poolEntries.length > 0}
    <article class="panel ui-card">
      <div class="ui-head">
        <h3 class="ui-title"><Icon name="users" class="h-5 w-5 text-muted" /> Commons Pool Live Status</h3>
      </div>
      <dl class="pool-list">
        {#each poolEntries as [k, v]}
          <div>
            <dt>{k}</dt>
            <dd class="font-mono">{String(v)}</dd>
          </div>
        {/each}
      </dl>
    </article>
  {/if}
</section>

<style>
  .stats-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 1rem;
    margin-top: 0.75rem;
  }
  @media (min-width: 768px) {
    .stats-grid {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }
  }
  .stat {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .stat strong {
    font-size: 1.25rem;
    font-weight: 500;
    color: var(--color-cream);
  }
  .mining-grid {
    display: grid;
    gap: 0.75rem;
  }
  @media (min-width: 1024px) {
    .mining-grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
  .pool-list {
    font-size: 0.95rem;
  }
  .pool-list > div {
    display: flex;
    justify-content: space-between;
    padding: 0.5rem 0;
    border-top: 1px solid var(--color-line);
  }
  .pool-list > div:first-child {
    border-top: 0;
  }
  .pool-list dt {
    color: var(--color-muted);
  }
</style>
