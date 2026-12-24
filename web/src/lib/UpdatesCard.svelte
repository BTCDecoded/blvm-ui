<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { getReleases, installNode, isMissing, jobRunning, normalizeJob, updateNode } from "./api";
  import { agoLabel, withV } from "./format";
  import Icon from "./Icon.svelte";
  import InstallProgress from "./InstallProgress.svelte";
  import Light from "./Light.svelte";
  import { ui } from "./status.svelte";
  import type { InstallJob, NodeVariant, ReleaseInfo } from "./types";

  // Design G.3 + D: installed vs latest from GET /api/node/releases, one button, progress from the job the host
  // carries in `managed.update` while it runs (same shape as /api/node/install).
  const m = $derived(ui.snap.managed!);
  const job = $derived(normalizeJob(m.update as unknown as Record<string, unknown>));
  const running = $derived(jobRunning(job));

  let rel = $state<ReleaseInfo | null>(null);
  let selectedVariant = $state<NodeVariant>("blvm");
  let err = $state("");
  let sending = $state(false);
  // The host has no release routes (every host before the updater): say so instead of guessing.
  let missing = $state(false);
  // How the last job ended, kept here because the host may reset `managed.update` to idle soon after.
  let outcome = $state<InstallJob | null>(null);
  let sawRunning = false;

  async function load(variant?: NodeVariant) {
    try {
      rel = await getReleases(false, variant);
      if (rel.variant) selectedVariant = rel.variant;
      err = "";
      missing = false;
    } catch (e) {
      if (isMissing(e)) {
        missing = true;
        err = "";
        return;
      }
      err = e instanceof Error ? e.message : "Could not check for updates.";
    }
  }
  function pickVariant(v: NodeVariant) {
    if (v === selectedVariant || running) return;
    selectedVariant = v;
    void load(v);
  }
  onMount(() => {
    void load();
    const id = setInterval(() => void load(selectedVariant), 30000);
    return () => clearInterval(id);
  });

  // `job` is a new object on every status poll; only a real phase change (a string) re-runs this, so a job
  // that lingers as done/failed does not re-fetch the releases on every poll.
  const jobPhase = $derived(job.phase);
  $effect(() => {
    const phase = jobPhase;
    untrack(() => {
      const j = job;
      if (jobRunning(j)) {
        sawRunning = true;
        outcome = null;
      } else if (phase === "done" || phase === "failed") {
        if (sawRunning || !outcome) outcome = j;
        sawRunning = false;
        void load();
      }
    });
  });

  const channel = $derived(rel?.channel ?? m.update.channel);
  const unsupported = $derived(!!rel && rel.platform === "unsupported");
  const installedTag = $derived(rel?.installed?.tag ?? null);
  const custom = $derived(m.custom_build && !installedTag);
  const shownInstalled = $derived(
    installedTag ? withV(installedTag) : m.node_version ? (custom ? `blvm ${m.node_version.replace(/^blvm\s+/, "")}` : withV(m.node_version)) : null,
  );
  const latestTag = $derived(rel?.latest?.tag ?? null);
  const noBinary = $derived(!installedTag && !m.node_version);
  const blocked = $derived(!!rel && !rel.can_install && !unsupported);
  // The official release cannot start on this computer (16 KB memory pages, Raspberry Pi 5). Absent: yes.
  const runsHere = $derived(rel?.runs_here !== false);
  const noRunText = $derived(rel?.runs_here_reason || "The current official node release does not run on this computer.");
  const canAct = $derived(!!rel && rel.can_install && !!latestTag && !running && (rel.available || custom || noBinary));

  const chip = $derived.by(() => {
    if (missing) return { health: "dead", text: "Not available" };
    if (running) return { health: "heal", text: "Updating…" };
    if (blocked) {
      if (channel === "store") return { health: "good", text: "Managed by the store" };
      if (!latestTag) return { health: "dead", text: "Unavailable" };
      return { health: "dead", text: "Off" };
    }
    if (unsupported) return { health: "dead", text: "Not available here" };
    if (!rel) return { health: "heal", text: "Checking…" };
    if (noBinary) return { health: "heal", text: "No node installed" };
    if (custom) return { health: "heal", text: "Custom build" };
    if (rel.available) return { health: "heal", text: "Update available" };
    return { health: "good", text: "Up to date" };
  });

  // `force`: the "Try anyway" button on a device the official release is not built for (16 KB memory pages).
  async function go(force = false) {
    if (!latestTag || sending || !rel) return;
    sending = true;
    err = "";
    outcome = null;
    try {
      // Nothing from a release installed yet (or a custom build): install. Otherwise: update.
      const d = installedTag
        ? await updateNode(latestTag, force, selectedVariant)
        : await installNode(latestTag, force, selectedVariant);
      if (d.ok === false) err = d.error || "The update could not start.";
    } catch (e) {
      err = e instanceof Error ? e.message : "The update could not start.";
    } finally {
      sending = false;
    }
  }

  const switchingVariant = $derived(
    !!installedTag && !!rel?.installed?.variant && rel.installed.variant !== selectedVariant,
  );
  const buttonText = $derived(
    noBinary
      ? `Install ${selectedVariant === "blvm-minimal" ? "BLVM Minimal " : ""}${withV(latestTag ?? "")}`
      : custom
        ? `Install official ${withV(latestTag ?? "")}`
        : switchingVariant
          ? `Switch to ${selectedVariant === "blvm-minimal" ? "BLVM Minimal" : "BLVM Standard"} ${withV(latestTag ?? "")}`
          : `Update to ${withV(latestTag ?? "")}`,
  );
</script>

<article class="panel ui-card">
  <div class="ui-head">
    <h2 class="ui-title"><Icon name="bolt" class="h-5 w-5 text-muted" /> Updates</h2>
    <span class="ui-chip"><Light health={chip.health} /> {chip.text}</span>
  </div>

  {#if missing}
    <p class="ui-lead">This version of the app cannot install node updates. The node program stays as it is.</p>
  {:else if unsupported}
    <p class="ui-lead">
      The console can install official node releases on Linux (x86_64 and aarch64) and Windows (x86_64). No build is
      published for this computer yet, so the node program stays as it is.
    </p>
  {:else if rel}
    {#if rel.variants && rel.variants.length > 0}
      <div class="variants" role="group" aria-label="Node binary flavor">
        {#each rel.variants as v (v.id)}
          <button
            type="button"
            class="variant-btn {selectedVariant === v.id ? 'is-on' : ''}"
            aria-pressed={selectedVariant === v.id}
            disabled={running}
            onclick={() => pickVariant(v.id)}
          >
            <span class="variant-title">{v.title}</span>
            <span class="variant-desc">{v.description}</span>
          </button>
        {/each}
      </div>
    {/if}
    <dl class="kv">
      <div>
        <dt>Installed</dt>
        <dd>
          {shownInstalled ?? "None yet"}
          {#if rel.installed?.variant === "blvm-minimal"}<span class="ui-chip">Minimal</span>{/if}
          {#if custom}<span class="ui-chip">Custom build</span>{/if}
        </dd>
      </div>
      <div><dt>Latest release</dt><dd>{latestTag ? withV(latestTag) : "—"}</dd></div>
      {#if rel.latest?.published_at}<div><dt>Published</dt><dd>{agoLabel(rel.latest.published_at)}</dd></div>{/if}
    </dl>

    {#if running}
      <InstallProgress {job} restart />
    {:else if outcome?.phase === "done"}
      <p class="ui-note mt-4 text-good">
        {outcome.tag ? `Now on ${withV(outcome.tag)}.` : "Done."}
      </p>
    {:else if outcome?.phase === "failed"}
      <p class="ui-note mt-4 {outcome.rolled_back ? 'ui-warn' : 'ui-bad'}">
        {outcome.error || "The update failed."}
        {outcome.rolled_back
          ? " Rolled back: your previous version is still in place."
          : outcome.error?.includes("Nothing was installed")
            ? ""
            : " Nothing was changed."}
      </p>
    {/if}

    {#if blocked}
      <p class="ui-note mt-4">
        {#if channel === "store"}
          {rel.reason || "Update from the Umbrel App Store. This console does not replace the node by itself on Umbrel."}
        {:else}
          {rel.reason || "Updates are turned off for this console."}
        {/if}
      </p>
    {:else}
      {#if canAct && !runsHere}
        <p id="upd-norun" class="ui-warn mt-4 text-[0.95rem]" role="alert">{noRunText}</p>
      {/if}
      <div class="act">
        <p class="ui-note min-w-0">
          {#if canAct}
            Checked against the release's published checksum before it is used. Releases are not signed yet.
            {#if rel.latest?.notes_url}<a class="ui-link" href={rel.latest.notes_url} target="_blank" rel="noopener noreferrer">Release notes</a>{/if}
          {:else if running}
            Keep this page open or close it: the update goes on either way.
          {:else if !latestTag}
            The latest release could not be checked. This needs an internet connection.
          {:else}
            You are on the latest release.
          {/if}
        </p>
        {#if canAct}
          <div class="flex flex-wrap gap-2">
            <button
              type="button"
              class="ui-btn"
              disabled={sending || m.switch !== null || !runsHere}
              aria-describedby={runsHere ? undefined : "upd-norun"}
              title={runsHere ? undefined : noRunText}
              onclick={() => go()}>{buttonText}</button
            >
            {#if !runsHere}
              <button type="button" class="ui-btn-ghost" disabled={sending || m.switch !== null} onclick={() => go(true)}>
                Try anyway (a newer release may support this device)
              </button>
            {/if}
          </div>
        {/if}
      </div>
      {#if canAct && runsHere && (m.process.state === "running" || m.process.state === "starting")}
        <p class="ui-note mt-2">Updating restarts the node. A syncing node can take a few minutes to save and stop first.</p>
      {/if}
    {/if}
  {:else if !err}
    <p class="ui-lead">Checking for updates…</p>
  {/if}
  {#if err}<p class="ui-note ui-bad mt-3" role="alert">{err}</p>{/if}
</article>

<style>
  .variants {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(13rem, 1fr));
    gap: 0.6rem;
    margin-bottom: 1rem;
  }
  .variant-btn {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    text-align: left;
    padding: 0.7rem 0.85rem;
    border-radius: 0.65rem;
    border: 1px solid var(--color-line);
    background: transparent;
    color: var(--color-cream);
    cursor: pointer;
    transition: border-color 0.15s, background 0.15s;
  }
  .variant-btn:hover:not(:disabled) {
    border-color: rgb(240 230 208 / 0.25);
  }
  .variant-btn.is-on {
    border-color: var(--color-orange);
    background: color-mix(in srgb, var(--color-orange) 12%, transparent);
  }
  .variant-title {
    font-weight: 600;
    font-size: 0.92rem;
  }
  .variant-desc {
    font-size: 0.8rem;
    color: var(--color-muted);
    line-height: 1.35;
  }
  .act {
    margin-top: 1.1rem;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
  }
</style>
