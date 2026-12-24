<script lang="ts">
  import { indexHistory } from "./api";
  import Icon from "./Icon.svelte";
  import Light from "./Light.svelte";
  import { ui } from "./status.svelte";

  const s = $derived(ui.snap);
  const online = $derived(s.connected && !s.frozen);

  let kind = $state<"address" | "script">("address");
  let query = $state("");
  let out = $state("");
  let err = $state("");
  let busy = $state(false);
  let copied = $state(false);

  const trimmed = $derived(query.trim());
  const scriptValid = $derived(trimmed.length > 0 && trimmed.length % 2 === 0 && /^[0-9a-fA-F]+$/.test(trimmed));
  const canSubmit = $derived(online && (kind === "script" ? scriptValid : trimmed.length > 0));

  async function run(e: Event) {
    e.preventDefault();
    if (!canSubmit || busy) return;
    busy = true;
    err = "";
    out = "";
    copied = false;
    try {
      const body = kind === "script" ? { script: trimmed } : { address: trimmed };
      const j = await indexHistory(body);
      if (j.ok === false) err = j.error || "not indexed yet";
      else out = JSON.stringify(j.result ?? [], null, 2);
    } catch (e2) {
      err = e2 instanceof Error ? e2.message : "Lookup failed.";
    } finally {
      busy = false;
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
      <h2 class="ui-title"><Icon name="cube" class="h-5 w-5 text-muted" /> Index</h2>
      <span class="ui-chip"><Light health={online ? "good" : "dead"} /> {online ? "Connected" : s.frozen ? "RPC frozen" : "Node offline"}</span>
    </div>
    <p class="ui-lead">Script history from the Address Index module. An address is turned into a script first.</p>
    {#if !online}<p class="ui-note mt-3">Node must be online to query the address index.</p>{/if}
    <form class="mt-4" onsubmit={run}>
      <div class="mb-3 flex flex-wrap gap-4" role="radiogroup" aria-label="Lookup type">
        <label class="ui-note flex items-center gap-1.5">
          <input type="radio" bind:group={kind} value="address" /> Address
        </label>
        <label class="ui-note flex items-center gap-1.5">
          <input type="radio" bind:group={kind} value="script" /> Script hex
        </label>
      </div>
      <label class="ui-label" for="idx-q">{kind === "script" ? "ScriptPubKey hex" : "Address"}</label>
      <div class="flex flex-wrap gap-2">
        <input
          id="idx-q"
          class="ui-input font-mono"
          bind:value={query}
          placeholder={kind === "script" ? "e.g. 51 or 0014…" : "Bitcoin address"}
          spellcheck="false"
        />
        <button type="submit" class="ui-btn" disabled={busy || !canSubmit}>Look up</button>
      </div>
      {#if kind === "script" && trimmed && !scriptValid}
        <p class="ui-note mt-2">Script hex must contain an even number of hexadecimal characters.</p>
      {/if}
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
