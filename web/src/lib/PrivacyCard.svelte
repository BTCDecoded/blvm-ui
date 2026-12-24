<script lang="ts">
  import { onMount } from "svelte";
  import { getSettings, patchSettings } from "./api";
  import Icon from "./Icon.svelte";
  import { ui } from "./status.svelte";

  const running = $derived(ui.snap.managed?.process.state === "running");

  let p2pListen = $state(true);
  let selfAdvertise = $state(true);
  let maxPeers = $state<string | number | null>("");
  let torProxy = $state("");
  let busy = $state(false);
  let msg = $state("");
  let err = $state("");
  let loaded = $state(false);

  onMount(async () => {
    try {
      const s = await getSettings();
      p2pListen = s.p2p_listen !== false;
      selfAdvertise = s.self_advertise !== false;
      maxPeers = s.max_peers != null ? String(s.max_peers) : "";
      torProxy = s.tor_proxy ?? "";
      loaded = true;
    } catch {
      loaded = true;
    }
  });

  async function save(e: Event) {
    e.preventDefault();
    if (busy) return;
    busy = true;
    err = "";
    msg = "";
    try {
      const trimmedPeers = String(maxPeers ?? "").trim();
      let parsedPeers: number | null = null;
      if (trimmedPeers !== "") {
        const n = Number(trimmedPeers);
        if (!Number.isInteger(n) || n < 1 || n > 1000) {
          throw new Error("Max outbound peers must be a whole number from 1 to 1000.");
        }
        parsedPeers = n;
      }
      const saved = await patchSettings({
        p2p_listen: p2pListen,
        self_advertise: selfAdvertise,
        max_peers: parsedPeers,
        tor_proxy: torProxy.trim() || null,
      });
      p2pListen = saved.p2p_listen !== false;
      selfAdvertise = saved.self_advertise !== false;
      maxPeers = saved.max_peers != null ? String(saved.max_peers) : "";
      torProxy = saved.tor_proxy ?? "";
      msg = running ? "Saved. Applies the next time the node restarts." : "Saved for the next start.";
    } catch (e2) {
      err = e2 instanceof Error ? e2.message : "Could not save P2P settings.";
    } finally {
      busy = false;
    }
  }
</script>

<article class="panel ui-card">
  <div class="ui-head">
    <h2 class="ui-title"><Icon name="network" class="h-5 w-5 text-muted" /> Privacy &amp; P2P</h2>
    {#if running}<span class="ui-chip">Applies on restart</span>{/if}
  </div>
  <p class="ui-lead">
    Written to <code>blvm.toml</code> before the node starts. Use a local Tor proxy (such as
    <code>socks5h://127.0.0.1:9050</code>) to route outbound traffic over Tor, or disable inbound listening for
    outbound-only sync.
  </p>

  <form class="mt-4 flex flex-col gap-3.5" onsubmit={save}>
    <div class="opt">
      <span>Accept inbound P2P connections</span>
      <button
        type="button"
        role="switch"
        aria-checked={p2pListen}
        aria-label="Accept inbound P2P connections"
        class="ui-switch"
        disabled={busy || !loaded}
        onclick={() => (p2pListen = !p2pListen)}
      ></button>
    </div>

    <div class="opt">
      <span>Advertise this node's address to peers</span>
      <button
        type="button"
        role="switch"
        aria-checked={selfAdvertise}
        aria-label="Advertise this node's address to peers"
        class="ui-switch"
        disabled={busy || !loaded}
        onclick={() => (selfAdvertise = !selfAdvertise)}
      ></button>
    </div>

    <div>
      <label class="ui-label" for="tor-proxy">Tor / SOCKS5 proxy</label>
      <input
        id="tor-proxy"
        class="ui-input font-mono"
        bind:value={torProxy}
        disabled={busy || !loaded}
        placeholder="socks5h://127.0.0.1:9050 (optional)"
        spellcheck="false"
        autocomplete="off"
      />
    </div>

    <div>
      <label class="ui-label" for="max-peers">Max outbound peers</label>
      <input
        id="max-peers"
        type="number"
        min="1"
        max="1000"
        class="ui-input font-mono"
        bind:value={maxPeers}
        disabled={busy || !loaded}
        placeholder="Node default"
      />
    </div>

    <div class="pt-1">
      <button type="submit" class="ui-btn" disabled={busy || !loaded}>
        {busy ? "Saving…" : "Save"}
      </button>
    </div>
    {#if msg}<p class="ui-note">{msg}</p>{/if}
    {#if err}<p class="ui-note ui-bad" role="alert">{err}</p>{/if}
  </form>
</article>

<style>
  .opt {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.35rem 0;
    font-size: 0.95rem;
    color: var(--color-muted);
  }
</style>
