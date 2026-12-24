<script lang="ts">
  import { rpcRead } from "./api";
  import Icon from "./Icon.svelte";

  const METHODS = [
    "help",
    "getblockchaininfo",
    "getblockcount",
    "getblockhash",
    "getblock",
    "getblockheader",
    "getmempoolinfo",
    "getrawmempool",
    "getpeerinfo",
    "getnetworkinfo",
    "decoderawtransaction",
    "gettxout",
    "getpruneinfo",
    "estimatesmartfee",
    "getrawtransaction",
    "validateaddress",
    "getaddressinfo",
  ];

  let method = $state("getblockchaininfo");
  let params = $state("[]");
  let out = $state("");
  let err = $state("");
  let busy = $state(false);

  async function run(e: Event) {
    e.preventDefault();
    if (busy) return;
    busy = true;
    err = "";
    out = "";
    try {
      const parsed = JSON.parse(params || "[]");
      if (!Array.isArray(parsed)) throw new Error("params must be a JSON array.");
      const result = await rpcRead(method, parsed);
      out = JSON.stringify(result, null, 2);
    } catch (e2) {
      err = e2 instanceof Error ? e2.message : "The call failed.";
    } finally {
      busy = false;
    }
  }
</script>

<section class="ui-page">
  <article class="panel ui-card">
    <div class="ui-head">
      <h2 class="ui-title"><Icon name="terminal" class="h-5 w-5 text-muted" /> RPC</h2>
    </div>
    <p class="ui-lead">Read-only node calls. Writes such as stop, broadcast, invalidate, and reconsider are refused.</p>
    <form class="mt-4" onsubmit={run}>
      <label class="ui-label" for="rpc-method">Method</label>
      <select id="rpc-method" class="ui-input" bind:value={method}>
        {#each METHODS as m}
          <option value={m}>{m}</option>
        {/each}
      </select>
      <label class="ui-label mt-3" for="rpc-params">Params (JSON array)</label>
      <textarea id="rpc-params" class="ui-input font-mono" rows="3" bind:value={params}></textarea>
      <div class="mt-3">
        <button type="submit" class="ui-btn" disabled={busy}>{busy ? "Calling…" : "Call"}</button>
      </div>
    </form>
    {#if err}<p class="ui-note ui-bad mt-3">{err}</p>{/if}
    {#if out}<pre class="ui-code mt-3">{out}</pre>{/if}
  </article>
</section>
