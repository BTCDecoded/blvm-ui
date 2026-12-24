<script lang="ts">
  import { broadcastTx, decodeTx, lookupTx, lookupTxOut } from "./api";
  import Confirm from "./Confirm.svelte";
  import Icon from "./Icon.svelte";

  let txid = $state("");
  let hex = $state("");
  let vout = $state("0");
  let out = $state("");
  let err = $state("");
  let busy = $state(false);
  let confirmOpen = $state(false);

  async function lookup(e: Event) {
    e.preventDefault();
    busy = true;
    err = "";
    out = "";
    try {
      const j = await lookupTx(txid.trim());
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
    busy = true;
    err = "";
    out = "";
    try {
      const j = await decodeTx(hex.trim());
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
    busy = true;
    err = "";
    out = "";
    try {
      const j = await lookupTxOut(txid.trim(), Number(vout));
      if (j.ok === false) err = j.error || "No unspent output.";
      else out = JSON.stringify(j.result, null, 2);
    } catch (e2) {
      err = e2 instanceof Error ? e2.message : "UTXO lookup failed.";
    } finally {
      busy = false;
    }
  }

  async function broadcast() {
    confirmOpen = false;
    busy = true;
    err = "";
    out = "";
    try {
      const j = await broadcastTx(hex.trim());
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
    </div>
    <p class="ui-lead">Look up a confirmed or mempool transaction, decode raw hex, or inspect an unspent output. This page never asks for a seed.</p>
    <form class="mt-4" onsubmit={lookup}>
      <label class="ui-label" for="tx-id">Transaction id</label>
      <div class="flex flex-wrap gap-2">
        <input id="tx-id" class="ui-input font-mono" bind:value={txid} spellcheck="false" />
        <button type="submit" class="ui-btn" disabled={busy || txid.trim().length !== 64}>Look up</button>
      </div>
    </form>
    <form class="mt-4" onsubmit={utxo}>
      <label class="ui-label" for="tx-vout">Output index</label>
      <div class="flex flex-wrap gap-2">
        <input id="tx-vout" class="ui-input" bind:value={vout} />
        <button type="submit" class="ui-btn-ghost" disabled={busy || txid.trim().length !== 64}>Show UTXO</button>
      </div>
    </form>
    <form class="mt-4" onsubmit={decode}>
      <label class="ui-label" for="tx-hex">Raw hex</label>
      <textarea id="tx-hex" class="ui-input font-mono" rows="3" bind:value={hex}></textarea>
      <div class="mt-3 flex flex-wrap gap-2">
        <button type="submit" class="ui-btn-ghost" disabled={busy || !hex.trim()}>Decode</button>
        <button type="button" class="ui-btn" disabled={busy || !hex.trim()} onclick={() => (confirmOpen = true)}>Broadcast</button>
      </div>
    </form>
    {#if err}<p class="ui-note ui-bad mt-3">{err}</p>{/if}
    {#if out}<pre class="ui-code mt-3">{out}</pre>{/if}
  </article>
</section>

<Confirm bind:open={confirmOpen} title="Broadcast this transaction?" confirmLabel="Broadcast" onconfirm={broadcast}>
  <p>The node will send this signed hex. This cannot be undone from the console.</p>
</Confirm>
