<script lang="ts">
  import { onMount } from "svelte";
  import { callSetting, getSettings, patchSettings } from "./api";
  import Confirm from "./Confirm.svelte";
  import { fmt } from "./format";
  import Icon from "./Icon.svelte";
  import Light from "./Light.svelte";
  import { chainLabel, examplePeerAddr } from "./networks";
  import Ring from "./Ring.svelte";
  import { ui } from "./status.svelte";

  const s = $derived(ui.snap);
  const online = $derived(s.connected && !s.frozen);

  const BAN_LABELS: Record<string, string> = {
    "3600": "1 hour",
    "86400": "24 hours",
    "604800": "7 days",
    "0": "permanently",
  };

  function banSummary(addr: string, secsStr: string): string {
    if (secsStr === "0") return `${addr} blocked permanently.`;
    return `${addr} blocked for ${BAN_LABELS[secsStr] ?? `${secsStr} seconds`}.`;
  }

  let addPeer = $state("");
  let addMode = $state<"onetry" | "add">("onetry");
  let removePeer = $state("");
  let savedPeers = $state<string[]>([]);
  let banAddr = $state("");
  let banSecs = $state("86400");
  let addMsg = $state("");
  let addErr = $state("");
  let banMsg = $state("");
  let banErr = $state("");
  let tableMsg = $state("");
  let tableErr = $state("");
  let netMsg = $state("");
  let netBusy = $state(false);
  let addBusy = $state(false);
  let banBusy = $state(false);
  let pendingBlock = $state<string | null>(null);
  let blockConfirmOpen = $state(false);
  let clearBansConfirmOpen = $state(false);

  onMount(async () => {
    try {
      const sset = await getSettings();
      savedPeers = sset.added_nodes ?? [];
    } catch {
      // Older or standalone host without /api/settings.
    }
  });

  const listenText = $derived(
    s.frozen
      ? "RPC frozen"
      : s.accepting_inbound && (s.connected || s.node_running)
        ? "Accepting inbound connections"
        : "Not listening",
  );

  function errText(err: unknown): string {
    return err instanceof Error ? err.message : String(err);
  }

  function fmtBanUntil(n: number | null): string {
    if (!n) return "Permanent";
    const d = new Date(n * 1000);
    return Number.isNaN(d.getTime()) ? String(n) : d.toLocaleString();
  }

  async function onAddPeer(e: Event) {
    e.preventDefault();
    const addr = addPeer.trim();
    if (!addr || addBusy) return;
    addBusy = true;
    addMsg = "";
    addErr = "";
    try {
      await callSetting("addnode", [addr, addMode]);
      addPeer = "";
      if (addMode === "add") {
        try {
          const sset = await getSettings();
          const next = Array.from(new Set([...(sset.added_nodes ?? []), addr]));
          await patchSettings({ added_nodes: next });
          savedPeers = next;
          addMsg = `Added ${addr} (saved for restarts).`;
        } catch {
          addMsg = `Added ${addr} to the running node (persistence unavailable on this host).`;
        }
      } else {
        addMsg = `Trying ${addr}.`;
      }
    } catch (err) {
      addErr = errText(err);
    } finally {
      addBusy = false;
    }
  }

  async function onRemovePeer(addr: string) {
    const gone = addr.trim();
    if (!gone || addBusy) return;
    addBusy = true;
    addMsg = "";
    addErr = "";
    try {
      await callSetting("addnode", [gone, "remove"]);
      try {
        const sset = await getSettings();
        const next = (sset.added_nodes ?? []).filter((a) => a !== gone);
        await patchSettings({ added_nodes: next });
        savedPeers = next;
      } catch {
        savedPeers = savedPeers.filter((a) => a !== gone);
      }
      addMsg = `Removed ${gone}.`;
      if (removePeer.trim() === gone) removePeer = "";
    } catch (err) {
      addErr = errText(err);
    } finally {
      addBusy = false;
    }
  }

  async function onBan(e: Event) {
    e.preventDefault();
    const addr = banAddr.trim();
    if (!addr || banBusy) return;
    banBusy = true;
    banMsg = "";
    banErr = "";
    try {
      const secs = Number(banSecs);
      await callSetting("setban", [addr, "add", secs]);
      banAddr = "";
      banMsg = banSummary(addr, banSecs);
    } catch (err) {
      banErr = errText(err);
    } finally {
      banBusy = false;
    }
  }

  async function clearBans() {
    clearBansConfirmOpen = false;
    if (banBusy) return;
    banBusy = true;
    banMsg = "";
    banErr = "";
    try {
      await callSetting("clearbanned", []);
      banMsg = "All bans cleared.";
    } catch (err) {
      banErr = errText(err);
    } finally {
      banBusy = false;
    }
  }

  function askBlockPeer(addr: string) {
    pendingBlock = addr;
    blockConfirmOpen = true;
  }

  async function confirmBlockPeer() {
    const addr = pendingBlock;
    blockConfirmOpen = false;
    pendingBlock = null;
    if (addr) await peerAct("block", addr);
  }

  async function peerAct(act: "disconnect" | "block" | "unban", addr: string) {
    if (!online) return;
    if (act === "unban") {
      banMsg = "";
      banErr = "";
    } else {
      tableMsg = "";
      tableErr = "";
    }
    try {
      if (act === "disconnect") {
        await callSetting("disconnectnode", [addr]);
        tableMsg = `Disconnected ${addr}.`;
      } else if (act === "block") {
        const secs = Number(banSecs);
        await callSetting("setban", [addr, "add", secs]);
        tableMsg = banSummary(addr, banSecs);
      } else {
        await callSetting("setban", [addr, "remove"]);
        banMsg = `Unbanned ${addr}.`;
      }
    } catch (err) {
      if (act === "unban") banErr = errText(err);
      else tableErr = errText(err);
    }
  }

  async function toggleNetwork() {
    if (netBusy || !s.connected) return;
    const on = !s.network_active;
    netBusy = true;
    try {
      await callSetting("setnetworkactive", [on]);
      ui.snap = { ...ui.snap, network_active: on };
      netMsg = on ? "Network is active." : "Peer activity paused.";
    } catch (err) {
      netMsg = errText(err);
    } finally {
      netBusy = false;
    }
  }
</script>

<section class="ui-page net-page">
  <div class="net-top">
    <article class="panel ui-card">
      <div class="ui-head">
        <h2 class="ui-title"><Icon name="network" class="h-5 w-5 text-muted" /> P2P Overview</h2>
        <span class="ui-chip"><Light health={s.health} /> {chainLabel(s.network) || "offline"}</span>
      </div>
      <div class="overview">
        <Ring
          inbound={s.inbound}
          outbound={s.outbound}
          centerValue={String(s.peers)}
          centerUnit="Peers"
          class="h-[8.5rem] w-[8.5rem] shrink-0"
        />
        <ul class="legend">
          <li>
            <span><i class="dot bg-outbound"></i>Outbound</span>
            <strong>{s.outbound}</strong>
          </li>
          <li>
            <span><i class="dot bg-inbound"></i>Inbound</span>
            <strong>{s.inbound}</strong>
          </li>
        </ul>
      </div>
      <div class="net-switch">
        <div class="min-w-0">
          <p class="font-medium">Network Active</p>
          <p class="ui-note flex items-center gap-2">
            <Light health={s.accepting_inbound && s.connected ? "good" : "dead"} />
            {netMsg || listenText}
          </p>
        </div>
        <button
          type="button"
          role="switch"
          aria-checked={!!s.network_active}
          aria-label="Network active"
          class="ui-switch"
          disabled={!s.connected || netBusy}
          onclick={toggleNetwork}
        ></button>
      </div>
    </article>

    <article class="panel ui-card">
      <div class="ui-head">
        <h2 class="ui-title"><Icon name="plus" class="h-5 w-5 text-muted" /> Add Peer</h2>
      </div>
      <p class="ui-lead">Connect to a peer at <code>IP:port</code>. One-try is a single attempt. Persistent stays after a restart.</p>
      <form class="mt-auto pt-5" onsubmit={onAddPeer}>
        <label class="ui-label" for="add-peer-addr">Peer Address</label>
        <div class="flex flex-wrap gap-2">
          <input
            id="add-peer-addr"
            class="ui-input"
            bind:value={addPeer}
            placeholder={examplePeerAddr(s.network)}
            spellcheck="false"
            autocomplete="off"
          />
          <button type="submit" class="ui-btn" disabled={!online || addBusy || !addPeer.trim()}>Add Peer</button>
        </div>
        <div class="mt-3 flex flex-wrap gap-4">
          <label class="flex cursor-pointer items-center gap-1.5 text-sm text-muted">
            <input type="radio" bind:group={addMode} value="onetry" /> One try
          </label>
          <label class="flex cursor-pointer items-center gap-1.5 text-sm text-muted">
            <input type="radio" bind:group={addMode} value="add" /> Persistent
          </label>
        </div>
        <div class="mt-3 flex flex-wrap gap-2">
          <input
            class="ui-input"
            bind:value={removePeer}
            placeholder="Remove persistent peer"
            aria-label="Remove persistent peer"
            spellcheck="false"
          />
          <button
            type="button"
            class="ui-btn-ghost"
            disabled={!online || addBusy || !removePeer.trim()}
            onclick={() => onRemovePeer(removePeer)}>Remove</button
          >
        </div>
        {#if savedPeers.length > 0}
          <ul class="saved-peers mt-3" aria-label="Saved persistent peers">
            {#each savedPeers as addr (addr)}
              <li>
                <span class="font-mono text-[0.82rem]">{addr}</span>
                <button
                  type="button"
                  class="ui-btn-ghost text-xs"
                  disabled={!online || addBusy}
                  onclick={() => onRemovePeer(addr)}
                >
                  Remove
                </button>
              </li>
            {/each}
          </ul>
        {/if}
        {#if addErr}
          <p class="ui-note ui-bad mt-3 min-h-[1.35rem]" role="alert">{addErr}</p>
        {:else}
          <p class="ui-note mt-3 min-h-[1.35rem]">{addMsg || (online ? "" : "Node must be online to add peers.")}</p>
        {/if}
      </form>
    </article>

    <article class="panel ui-card">
      <div class="ui-head">
        <h2 class="ui-title"><Icon name="shield" class="h-5 w-5 text-muted" /> Block Address</h2>
        <button
          type="button"
          class="ui-btn-ghost is-danger"
          disabled={!online || banBusy || !s.banned?.length}
          onclick={() => (clearBansConfirmOpen = true)}
        >
          Clear All Bans
        </button>
      </div>
      <p class="ui-lead">Ban an address. Choose how long the ban lasts. Subnets are not accepted.</p>
      <form class="mt-auto pt-5" onsubmit={onBan}>
        <label class="ui-label" for="ban-addr">Address To Block</label>
        <div class="flex flex-wrap gap-2">
          <input
            id="ban-addr"
            class="ui-input"
            bind:value={banAddr}
            placeholder={examplePeerAddr(s.network)}
            spellcheck="false"
            autocomplete="off"
          />
          <button type="submit" class="ui-btn" disabled={!online || banBusy || !banAddr.trim()}>Block</button>
        </div>
        <label class="ui-label mt-3" for="ban-secs">Ban duration</label>
        <select id="ban-secs" class="ui-input" bind:value={banSecs}>
          <option value="3600">1 hour</option>
          <option value="86400">24 hours</option>
          <option value="604800">7 days</option>
          <option value="0">Permanent</option>
        </select>
        {#if banErr}
          <p class="ui-note ui-bad mt-3 min-h-[1.35rem]" role="alert">{banErr}</p>
        {:else}
          <p class="ui-note mt-3 min-h-[1.35rem]">{banMsg}</p>
        {/if}
      </form>
    </article>
  </div>

  <div class="net-bottom">
    <article class="panel ui-card">
      <div class="ui-head">
        <h2 class="ui-title"><Icon name="users" class="h-5 w-5 text-muted" /> Connected Peers</h2>
        <span class="text-[1.1375rem] font-medium">{s.peer_rows?.length ?? 0}</span>
      </div>
      <div class="ui-table-wrap peers-wrap">
        <table class="ui-table">
          <thead>
            <tr><th>Address</th><th>Direction</th><th>Ping</th><th>Synced</th><th class="col-agent">Agent</th><th class="text-right">Actions</th></tr>
          </thead>
          <tbody>
            {#if !s.peer_rows?.length}
              <tr><td class="ui-empty" colspan="6">{online ? "No peers connected yet" : "Node is offline"}</td></tr>
            {:else}
              {#each s.peer_rows as p (p.addr)}
                <tr>
                  <td class="font-mono text-[0.85rem]">
                    {p.addr}
                    <span class="agent-inline" title={p.subver}>{p.subver || "—"}</span>
                  </td>
                  <td>
                    <span class="flex items-center gap-2">
                      <i class="dot {p.inbound ? 'bg-inbound' : 'bg-outbound'}"></i>{p.inbound ? "Inbound" : "Outbound"}
                    </span>
                  </td>
                  <td class="text-muted">{p.ping_ms != null ? `${Math.round(p.ping_ms)} ms` : "—"}</td>
                  <td class="text-muted">{p.synced_blocks != null && p.synced_blocks >= 0 ? fmt(p.synced_blocks) : "—"}</td>
                  <td class="col-agent max-w-[14rem] truncate text-muted" title={`${p.subver || ""} ${p.bytes_sent ?? ""}/${p.bytes_recv ?? ""} ${p.services || ""}`}>{p.subver || "—"}</td>
                  <td>
                    <div class="row-actions">
                      <button type="button" class="ui-btn-ghost" disabled={!online} onclick={() => peerAct("disconnect", p.addr)}>Disconnect</button>
                      <button type="button" class="ui-btn-ghost is-danger" disabled={!online} onclick={() => askBlockPeer(p.addr)}>Block</button>
                    </div>
                  </td>
                </tr>
              {/each}
            {/if}
          </tbody>
        </table>
      </div>
      {#if tableErr}
        <p class="ui-note ui-bad mt-3" role="alert">{tableErr}</p>
      {:else if tableMsg}
        <p class="ui-note mt-3">{tableMsg}</p>
      {/if}
    </article>

    <article class="panel ui-card">
      <div class="ui-head">
        <h2 class="ui-title"><Icon name="shield" class="h-5 w-5 text-muted" /> Blocked Peers</h2>
        <span class="text-[1.1375rem] font-medium">{s.banned?.length ?? 0}</span>
      </div>
      <div class="ui-table-wrap ban-wrap">
        <table class="ui-table">
          <thead>
            <tr><th>Address</th><th>Until</th><th class="text-right">Actions</th></tr>
          </thead>
          <tbody>
            {#if !s.banned?.length}
              <tr><td class="ui-empty" colspan="3">No blocked addresses</td></tr>
            {:else}
              {#each s.banned as b (b.address)}
                <tr>
                  <td class="font-mono text-[0.85rem]">{b.address}</td>
                  <td class="text-muted">{fmtBanUntil(b.banned_until)}</td>
                  <td>
                    <div class="row-actions">
                      <button type="button" class="ui-btn-ghost" disabled={!online} onclick={() => peerAct("unban", b.address)}>Unban</button>
                    </div>
                  </td>
                </tr>
              {/each}
            {/if}
          </tbody>
        </table>
      </div>
    </article>
  </div>
</section>

<Confirm
  bind:open={blockConfirmOpen}
  title={`Block ${pendingBlock ?? "peer"}?`}
  confirmLabel="Block peer"
  onconfirm={confirmBlockPeer}
  oncancel={() => (pendingBlock = null)}
>
  <p>
    {banSecs === "0"
      ? `Block ${pendingBlock ?? "this peer"} permanently?`
      : `Block ${pendingBlock ?? "this peer"} for ${BAN_LABELS[banSecs] ?? `${banSecs} seconds`}?`}
    You can unban it later from Blocked Peers.
  </p>
</Confirm>

<Confirm
  bind:open={clearBansConfirmOpen}
  title="Clear all blocked peers?"
  confirmLabel="Clear all bans"
  onconfirm={clearBans}
>
  <p>
    This removes all {s.banned?.length ?? 0} address{s.banned?.length === 1 ? "" : "es"} from the node's ban list and allows them to reconnect.
  </p>
</Confirm>

<style>
  /* Fill the window; the peer tables scroll inside their cards. */
  .net-page {
    flex: 1 1 auto;
    min-height: 0;
  }
  /* Narrow cards: the agent moves under the address. On a phone the remaining columns still
     do not fit, so the row stacks and Disconnect / Block stay on the card. */
  .peers-wrap,
  .ban-wrap {
    container-type: inline-size;
  }
  .row-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }
  .agent-inline {
    display: none;
  }
  @container (max-width: 48rem) {
    .col-agent {
      display: none;
    }
    .agent-inline {
      display: block;
      max-width: 18rem;
      margin-top: 0.2rem;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      font-family: var(--font-sans);
      font-size: 0.8rem;
      color: var(--color-muted);
    }
  }
  @container (max-width: 32rem) {
    .ui-table thead {
      display: none;
    }
    .ui-table tr {
      display: flex;
      flex-direction: column;
      align-items: flex-start;
      gap: 0.35rem;
      padding: 0.85rem 1rem;
      border-top: 1px solid var(--color-line);
    }
    .ui-table td {
      display: block;
      width: 100%;
      border: 0;
      padding: 0;
      overflow-wrap: anywhere;
    }
    .row-actions {
      justify-content: flex-start;
    }
  }
  .net-top,
  .net-bottom {
    display: grid;
    gap: 0.75rem;
  }
  .net-bottom {
    flex: 1 1 auto;
    min-height: 18rem;
  }
  /* Peer tables scroll inside their cards instead of stretching the page. */
  .net-bottom > :global(.ui-card) {
    min-height: 0;
  }
  @media (min-width: 1024px) {
    .net-top {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
    .net-bottom {
      grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr);
    }
  }
  .overview {
    padding-bottom: 1.1rem;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 1.5rem;
  }
  .legend {
    display: grid;
    grid-template-columns: auto auto;
    column-gap: 0.9rem;
    row-gap: 0.55rem;
    font-size: 1.05rem;
    color: var(--color-muted);
  }
  .legend li {
    display: contents;
  }
  .legend span {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .legend strong {
    justify-self: end;
    font-size: 1.3rem;
    font-weight: 500;
    color: var(--color-cream);
  }
  .dot {
    display: inline-block;
    width: 0.65rem;
    height: 0.65rem;
    flex-shrink: 0;
    border-radius: 999px;
  }
  .net-switch {
    margin-top: auto;
    padding-top: 1.1rem;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    border-top: 1px solid var(--color-line);
  }
  code {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.88em;
    color: var(--color-cream);
  }
  .saved-peers {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    padding-top: 0.5rem;
    border-top: 1px solid var(--color-line);
  }
  .saved-peers li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    color: var(--color-muted);
  }
</style>
