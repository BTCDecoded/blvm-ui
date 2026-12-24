<script lang="ts">
  import { rpcRead } from "./api";
  import Icon from "./Icon.svelte";
  import Light from "./Light.svelte";
  import { ui } from "./status.svelte";

  const METHODS: { name: string; hint: string }[] = [
    { name: "help", hint: "[]" },
    { name: "getblockchaininfo", hint: "[]" },
    { name: "getblockcount", hint: "[]" },
    { name: "getblockhash", hint: "[0]" },
    { name: "getblock", hint: '["<blockhash>", 1]' },
    { name: "getblockheader", hint: '["<blockhash>", true]' },
    { name: "getmempoolinfo", hint: "[]" },
    { name: "getrawmempool", hint: "[false]" },
    { name: "getpeerinfo", hint: "[]" },
    { name: "getnetworkinfo", hint: "[]" },
    { name: "decoderawtransaction", hint: '["<rawtx_hex>"]' },
    { name: "gettxout", hint: '["<txid>", 0]' },
    { name: "getpruneinfo", hint: "[]" },
    { name: "estimatesmartfee", hint: "[6]" },
    { name: "getrawtransaction", hint: '["<txid>", true]' },
    { name: "validateaddress", hint: '["<address>"]' },
    { name: "getaddressinfo", hint: '["<address>"]' },
  ];

  const s = $derived(ui.snap);
  const online = $derived(s.connected && !s.frozen);

  let method = $state("getblockchaininfo");
  let params = $state("[]");
  let out = $state("");
  let err = $state("");
  let busy = $state(false);
  let copied = $state(false);

  const methodHint = $derived(METHODS.find((m) => m.name === method)?.hint ?? "[]");
  let lastMethodHint = "[]";

  $effect(() => {
    const nextHint = methodHint;
    if (nextHint !== lastMethodHint) {
      const cur = params.trim();
      if (cur === "" || cur === lastMethodHint) {
        params = nextHint;
      }
      lastMethodHint = nextHint;
    }
  });

  async function execute() {
    if (busy || !online) return;
    busy = true;
    err = "";
    out = "";
    copied = false;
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

  function run(e: Event) {
    e.preventDefault();
    void execute();
  }

  function onParamsKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
      e.preventDefault();
      void execute();
    }
  }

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
</script>

<section class="ui-page">
  <article class="panel ui-card">
    <div class="ui-head">
      <h2 class="ui-title"><Icon name="terminal" class="h-5 w-5 text-muted" /> RPC</h2>
      <span class="ui-chip"><Light health={online ? "good" : "dead"} /> {online ? "Connected" : s.frozen ? "RPC frozen" : "Node offline"}</span>
    </div>
    <p class="ui-lead">Read-only node calls. Writes such as stop, broadcast, invalidate, and reconsider are refused.</p>
    <form class="mt-4" onsubmit={run}>
      <label class="ui-label" for="rpc-method">Method</label>
      <select id="rpc-method" class="ui-input" bind:value={method}>
        {#each METHODS as m}
          <option value={m.name}>{m.name}</option>
        {/each}
      </select>
      <div class="mt-3 flex items-center justify-between gap-2">
        <label class="ui-label !mb-0" for="rpc-params">Params (JSON array)</label>
        <button type="button" class="ui-link text-xs font-mono" onclick={() => (params = methodHint)}>
          Use template: {methodHint}
        </button>
      </div>
      <textarea
        id="rpc-params"
        class="ui-input mt-1.5 font-mono"
        rows="3"
        bind:value={params}
        placeholder={methodHint}
        onkeydown={onParamsKey}
        spellcheck="false"
      ></textarea>
      <div class="mt-3 flex flex-wrap items-center gap-3">
        <button type="submit" class="ui-btn" disabled={busy || !online}>{busy ? "Calling…" : "Call"}</button>
        <span class="ui-note">{online ? "Tip: press Ctrl+Enter (Cmd+Enter on macOS) to run." : "Start the node to run RPC calls."}</span>
      </div>
    </form>
    {#if err}<p class="ui-note ui-bad mt-3" role="alert">{err}</p>{/if}
    {#if out}
      <div class="ui-out-head">
        <span class="ui-label !mb-0">Result</span>
        <button type="button" class="ui-btn-ghost text-xs" onclick={copyOut}>{copied ? "Copied" : "Copy JSON"}</button>
      </div>
      <pre class="ui-code ui-code-scroll">{out}</pre>
    {/if}
  </article>
</section>
