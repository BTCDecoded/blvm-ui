<script lang="ts">
  import { invalidateBlock, reconsiderBlock } from "./api";
  import Confirm from "./Confirm.svelte";
  import Icon from "./Icon.svelte";
  import { ui } from "./status.svelte";

  const HEX64 = /^[0-9a-fA-F]{64}$/;
  const online = $derived(ui.snap.connected && !ui.snap.frozen);

  let hash = $state("");
  let msg = $state("");
  let err = $state("");
  let busy = $state(false);
  let action = $state<"invalidate" | "reconsider" | null>(null);
  let confirmOpen = $state(false);

  const hashValid = $derived(HEX64.test(hash.trim()));

  function ask(next: "invalidate" | "reconsider") {
    action = next;
    confirmOpen = true;
  }

  async function run() {
    if (!action) return;
    confirmOpen = false;
    busy = true;
    err = "";
    msg = "";
    try {
      const j = action === "invalidate" ? await invalidateBlock(hash.trim()) : await reconsiderBlock(hash.trim());
      if (j.ok === false) err = j.error || "The node refused that block.";
      else msg = action === "invalidate" ? `Invalidated ${hash.trim()}.` : `Reconsidered ${hash.trim()}.`;
    } catch (e) {
      err = e instanceof Error ? e.message : "The request failed.";
    } finally {
      busy = false;
    }
  }
</script>

<article class="panel ui-card">
  <div class="ui-head">
    <h2 class="ui-title"><Icon name="cube" class="h-5 w-5 text-muted" /> Chain repair</h2>
  </div>
  <p class="ui-lead">Invalidate or reconsider one block by hash. Reindex is not available on this node.</p>
  <label class="ui-label mt-4" for="repair-hash">Block hash</label>
  <input id="repair-hash" class="ui-input font-mono" bind:value={hash} placeholder="64 hex characters" spellcheck="false" />
  <div class="mt-3 flex flex-wrap gap-2">
    <button type="button" class="ui-btn-ghost" disabled={busy || !online || !hashValid} onclick={() => ask("invalidate")}>Invalidate</button>
    <button type="button" class="ui-btn" disabled={busy || !online || !hashValid} onclick={() => ask("reconsider")}>Reconsider</button>
  </div>
  {#if !online}<p class="ui-note mt-3">Node must be online to invalidate or reconsider blocks.</p>{/if}
  {#if msg}<p class="ui-note mt-3">{msg}</p>{/if}
  {#if err}<p class="ui-note ui-bad mt-3" role="alert">{err}</p>{/if}
</article>

<Confirm
  bind:open={confirmOpen}
  title={action === "reconsider" ? `Reconsider ${hash}?` : `Invalidate ${hash}?`}
  confirmLabel={action === "reconsider" ? "Reconsider" : "Invalidate"}
  onconfirm={run}
>
  <p>{action === "reconsider" ? "This clears the invalid mark on that block. This node does not reconnect the block by itself." : "This disconnects that block from the node's active chain."}</p>
</Confirm>
