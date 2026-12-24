<script lang="ts">
  import { broadcastTx, decodeTx, lookupTx, lookupTxOut } from "./api";
  import Confirm from "./Confirm.svelte";
  import Icon from "./Icon.svelte";
  import Light from "./Light.svelte";
  import { ui } from "./status.svelte";

  const HEX64 = /^[0-9a-fA-F]{64}$/;
  const EVEN_HEX = /^[0-9a-fA-F]+$/;
  const s = $derived(ui.snap);
  const online = $derived(s.connected && !s.frozen);

  let txid = $state("");
  let hex = $state("");
  let vout = $state<string | number | null>("0");
  let out = $state("");
  let err = $state("");
  let busy = $state(false);
  let confirmOpen = $state(false);
  let copied = $state(false);

  const txidTrimmed = $derived(txid.trim());
  const txidValid = $derived(HEX64.test(txidTrimmed));
  const voutStr = $derived(String(vout ?? "").trim());
  const voutValid = $derived(/^\d+$/.test(voutStr));
  const hexTrimmed = $derived(hex.trim());
  const hexValid = $derived(
    hexTrimmed.length > 0 && hexTrimmed.length % 2 === 0 && EVEN_HEX.test(hexTrimmed),
  );

  async function copyOut() {
    if (!out) return;
    try {
      await navigator.clipboard.writeText(out);
      copied = true;
      setTimeout(() => (copied = false), 1400);
    } catch {
      copied = false;
    }
  }

  async function lookup(e: Event) {
    e.preventDefault();
    if (!txidValid || busy) return;
    busy = true;
    err = "";
    out = "";
    copied = false;
    try {
      const j = await lookupTx(txidTrimmed);
      if (j.ok === false) err = j.error || "Transaction not found";
      else out = JSON.stringify(j.result, null, 2);
    } catch (e2) {
      err = e2 instanceof Error ? e2.message : "Lookup failed.";
    } finally {
      busy = false;
    }
  }

  async function decode(e: Event) {
    e.preventDefault();
    if (!hexValid || busy) return;
    busy = true;
    err = "";
    out = "";
    copied = false;
    try {
      const j = await decodeTx(hexTrimmed);
      if (j.ok === false) err = j.error || "Could not decode that hex.";
      else out = JSON.stringify(j.result, null, 2);
    } catch (e2) {
      err = e2 instanceof Error ? e2.message : "Decode failed.";
    } finally {
      busy = false;
    }
  }

  async function utxo(e: Event) {
    e.preventDefault();
    if (!txidValid || !voutValid || busy) return;
    busy = true;
    err = "";
    out = "";
    copied = false;
    try {
      const j = await lookupTxOut(txidTrimmed, Number.parseInt(voutStr, 10));
      if (j.ok === false) err = j.error || "No unspent output.";
      else if (j.result == null) err = "Output is spent or does not exist.";
      else out = JSON.stringify(j.result, null, 2);
    } catch (e2) {
      err = e2 instanceof Error ? e2.message : "UTXO lookup failed.";
    } finally {
      busy = false;
    }
  }

  async function broadcast() {
    confirmOpen = false;
    if (!hexValid || busy) return;
    busy = true;
    err = "";
    out = "";
    copied = false;
    try {
      const j = await broadcastTx(hexTrimmed);
      if (j.ok === false) err = j.error || "Transaction rejected by mempool policy";
      else out = typeof j.txid === "string" ? j.txid : JSON.stringify(j.txid);
    } catch (e2) {
      err = e2 instanceof Error ? e2.message : "Broadcast failed.";
    } finally {
      busy = false;
    }
  }
</script>

<section class="ui-page">
  <article class="panel ui-card">
    <div class="ui-head">
      <h2 class="ui-title"><Icon name="link" class="h-5 w-5 text-muted" /> Transactions</h2>
      <span class="ui-chip"><Light health={online ? "good" : "dead"} /> {online ? "Connected" : s.frozen ? "RPC frozen" : "Node offline"}</span>
    </div>
    <p class="ui-lead">Look up a confirmed or mempool transaction, decode raw hex, or inspect an unspent output. This page never asks for a seed.</p>
    {#if !online}<p class="ui-note mt-3">Node must be online to query or broadcast transactions.</p>{/if}
    <form class="mt-4" onsubmit={lookup}>
      <label class="ui-label" for="tx-id">Transaction id</label>
      <div class="flex flex-wrap gap-2">
        <input id="tx-id" class="ui-input font-mono" bind:value={txid} placeholder="64 hex characters" spellcheck="false" />
        <button type="submit" class="ui-btn" disabled={busy || !online || !txidValid}>Look up</button>
      </div>
      {#if txidTrimmed && !txidValid}
        <p class="ui-note mt-1.5">Enter a 64-character hexadecimal txid.</p>
      {/if}
    </form>
    <form class="mt-4" onsubmit={utxo}>
      <label class="ui-label" for="tx-vout">Output index (uses Transaction id above)</label>
      <div class="flex flex-wrap gap-2">
        <input id="tx-vout" type="number" min="0" step="1" inputmode="numeric" class="ui-input max-w-[10rem]" bind:value={vout} />
        <button type="submit" class="ui-btn-ghost" disabled={busy || !online || !txidValid || !voutValid}>Show UTXO</button>
      </div>
    </form>
    <form class="mt-4" onsubmit={decode}>
      <label class="ui-label" for="tx-hex">Raw hex</label>
      <textarea id="tx-hex" class="ui-input font-mono" rows="3" bind:value={hex} spellcheck="false"></textarea>
      {#if hexTrimmed && !hexValid}
        <p class="ui-note mt-1.5">Raw transaction must contain an even number of hexadecimal characters.</p>
      {/if}
      <div class="mt-3 flex flex-wrap gap-2">
        <button type="submit" class="ui-btn-ghost" disabled={busy || !online || !hexValid}>Decode</button>
        <button type="button" class="ui-btn" disabled={busy || !online || !hexValid} onclick={() => (confirmOpen = true)}>Broadcast</button>
      </div>
    </form>
    {#if err}<p class="ui-note ui-bad mt-3" role="alert">{err}</p>{/if}
    {#if out}
      <div class="ui-out-head">
        <span class="ui-label !mb-0">Result</span>
        <button type="button" class="ui-btn-ghost text-xs" onclick={copyOut}>{copied ? "Copied" : "Copy"}</button>
      </div>
      <pre class="ui-code ui-code-scroll">{out}</pre>
    {/if}
  </article>
</section>

<Confirm bind:open={confirmOpen} title="Broadcast this transaction?" confirmLabel="Broadcast" onconfirm={broadcast}>
  <p>The node will send this signed hex. This cannot be undone from the console.</p>
</Confirm>
