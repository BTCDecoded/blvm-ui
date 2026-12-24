<script lang="ts">
  import { onMount } from "svelte";
  import { loginConsole } from "./api";
  import Icon from "./Icon.svelte";

  let { onsuccess }: { onsuccess: () => void } = $props();
  let password = $state("");
  let err = $state("");
  let busy = $state(false);
  let inputEl: HTMLInputElement | undefined = $state();

  onMount(() => {
    inputEl?.focus();
  });

  async function submit(e: Event) {
    e.preventDefault();
    if (!password || busy) return;
    busy = true;
    err = "";
    try {
      await loginConsole(password);
      password = "";
      onsuccess();
    } catch (e2) {
      err = e2 instanceof Error ? e2.message : "Could not sign in.";
    } finally {
      busy = false;
    }
  }
</script>

<section class="mx-auto my-auto w-full max-w-md">
  <article class="panel ui-card">
    <div class="ui-head">
      <h2 class="ui-title"><Icon name="settings" class="h-5 w-5 text-muted" /> Console Sign In</h2>
    </div>
    <p class="ui-lead">
      This console is protected by <code>BLVM_UI_PASSWORD</code>. Enter the password to view and control your node.
    </p>
    <form class="mt-5 flex flex-col gap-3" onsubmit={submit}>
      <label class="ui-label" for="console-pw">Password</label>
      <input
        id="console-pw"
        type="password"
        class="ui-input"
        bind:this={inputEl}
        bind:value={password}
        autocomplete="current-password"
        placeholder="Console password"
      />
      <div class="pt-1">
        <button type="submit" class="ui-btn" disabled={busy || !password}>
          {busy ? "Signing in…" : "Sign in"}
        </button>
      </div>
      {#if err}<p class="ui-note ui-bad" role="alert">{err}</p>{/if}
    </form>
  </article>
</section>
