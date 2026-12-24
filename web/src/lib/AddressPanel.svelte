<script lang="ts">
  import { lookupAddress } from "./api";
  import Icon from "./Icon.svelte";
  import Light from "./Light.svelte";
  import { ui } from "./status.svelte";

  const s = $derived(ui.snap);
  const online = $derived(s.connected && !s.frozen);

  let address = $state("");
  let out = $state("");
  let err = $state("");
  let busy = $state(false);
  let copied = $state(false);

  async function run(e: Event) {
    e.preventDefault();
    if (!online || !address.trim() || busy) return;
    busy = true;
    err = "";
    out = "";
    copied = false;
    try {
      const j = await lookupAddress(address.trim());
      if (j.ok === false) {
        err = j.error || "address index is not enabled";
        if (j.validate) out = JSON.stringify(j.validate, null, 2);
      } else {
        out = JSON.stringify({ validate: j.validate, info: j.info }, null, 2);
      }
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
      <h2 class="ui-title"><Icon name="pin" class="h-5 w-5 text-muted" /> Address</h2>
      <span class="ui-chip"><Light health={online ? "good" : "dead"} /> {online ? "Connected" : s.frozen ? "RPC frozen" : "Node offline"}</span>
    </div>
    <p class="ui-lead">Validate an address and, when the node address index is on, read its history from the node.</p>
    {#if !online}<p class="ui-note mt-3">Node must be online to validate or look up addresses.</p>{/if}
    <form class="mt-4" onsubmit={run}>
      <label class="ui-label" for="addr">Address</label>
      <div class="flex flex-wrap gap-2">
        <input id="addr" class="ui-input font-mono" bind:value={address} placeholder="Bitcoin address" spellcheck="false" />
        <button type="submit" class="ui-btn" disabled={busy || !online || !address.trim()}>Look up</button>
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
