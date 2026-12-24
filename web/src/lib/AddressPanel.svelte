<script lang="ts">
  import { lookupAddress } from "./api";
  import Icon from "./Icon.svelte";

  let address = $state("");
  let out = $state("");
  let err = $state("");
  let busy = $state(false);

  async function run(e: Event) {
    e.preventDefault();
    busy = true;
    err = "";
    out = "";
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
</script>

<section class="ui-page">
  <article class="panel ui-card">
    <div class="ui-head">
      <h2 class="ui-title"><Icon name="pin" class="h-5 w-5 text-muted" /> Address</h2>
    </div>
    <p class="ui-lead">Validate an address and, when the node address index is on, read its history from the node.</p>
    <form class="mt-4" onsubmit={run}>
      <label class="ui-label" for="addr">Address</label>
      <div class="flex flex-wrap gap-2">
        <input id="addr" class="ui-input font-mono" bind:value={address} spellcheck="false" />
        <button type="submit" class="ui-btn" disabled={busy || !address.trim()}>Look up</button>
      </div>
    </form>
    {#if err}<p class="ui-note ui-bad mt-3">{err}</p>{/if}
    {#if out}<pre class="ui-code mt-3">{out}</pre>{/if}
  </article>
</section>
