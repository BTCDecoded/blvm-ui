<script lang="ts">
  import { indexHistory } from "./api";
  import Icon from "./Icon.svelte";

  let query = $state("");
  let out = $state("");
  let err = $state("");
  let busy = $state(false);

  async function run(e: Event) {
    e.preventDefault();
    busy = true;
    err = "";
    out = "";
    try {
      const q = query.trim();
      const body = /^[0-9a-fA-F]+$/.test(q) && q.length > 40 ? { script: q } : { address: q };
      const j = await indexHistory(body);
      if (j.ok === false) err = j.error || "not indexed yet";
      else out = JSON.stringify(j.result ?? [], null, 2);
    } catch (e2) {
      err = e2 instanceof Error ? e2.message : "Lookup failed.";
    } finally {
      busy = false;
    }
  }
</script>

<section class="ui-page">
  <article class="panel ui-card">
    <div class="ui-head">
      <h2 class="ui-title"><Icon name="cube" class="h-5 w-5 text-muted" /> Index</h2>
    </div>
    <p class="ui-lead">Script history from the Address Index module. An address is turned into a script first.</p>
    <form class="mt-4" onsubmit={run}>
      <label class="ui-label" for="idx-q">Address or script hex</label>
      <div class="flex flex-wrap gap-2">
        <input id="idx-q" class="ui-input font-mono" bind:value={query} spellcheck="false" />
        <button type="submit" class="ui-btn" disabled={busy || !query.trim()}>Look up</button>
      </div>
    </form>
    {#if err}<p class="ui-note ui-bad mt-3">{err}</p>{/if}
    {#if out}<pre class="ui-code mt-3">{out}</pre>{/if}
  </article>
</section>
