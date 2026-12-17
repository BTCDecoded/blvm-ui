<script lang="ts">
  import { untrack } from "svelte";
  import { cubicOut } from "svelte/easing";
  import { fetchBlock } from "./api";
  import BlockCube from "./BlockCube.svelte";
  import { fmt } from "./format";
  import Icon from "./Icon.svelte";
  import Light from "./Light.svelte";
  import { fmtBytes } from "./networks";
  import { ui } from "./status.svelte";
  import type { BlockInfo, FeedItem } from "./types";

  const s = $derived(ui.snap);
  let known = $state(new Set<string>());
  let lastRpc = $state("");

  // Block inspector drawer state.
  let selectedHeight = $state<number | null>(null);
  let blockInfo = $state<BlockInfo | null>(null);
  let blockLoading = $state(false);
  let blockErr = $state("");
  let hashCopied = $state(false);

  async function inspectHeight(height: number) {
    selectedHeight = height;
    blockLoading = true;
    blockErr = "";
    hashCopied = false;
    try {
      blockInfo = await fetchBlock({ height });
    } catch (e) {
      blockInfo = null;
      blockErr = e instanceof Error ? e.message : `Could not load block ${height}.`;
    } finally {
      blockLoading = false;
    }
  }

  function closeInspector() {
    selectedHeight = null;
    blockInfo = null;
    blockErr = "";
  }

  async function copyHash(h: string) {
    try {
      await navigator.clipboard.writeText(h);
      hashCopied = true;
      setTimeout(() => (hashCopied = false), 1400);
    } catch {
      hashCopied = false;
    }
  }

  let stage = $state<HTMLOListElement | undefined>();
  let cubePx = $state(143);
  // Whole blocks on screen. The half block fading out on the left is extra.
  let visible = $state(4);
  const GAP = 16;
  const PEEK = 0.5;
  const MIN_VISIBLE = 3;

  // First sync (`ibd`): the host sends one tile per height while the tip creeps forward by a few blocks per poll,
  // and each one would slide in over 650 ms, which reads like a counter although the node validated a handful of
  // blocks in that second. So the rail builds its own list from the polls it sees: at most ONE new tile per poll,
  // showing the newest height, with "+N" on it when the tip moved by more than one. Near the tip (`ibd` false)
  // blocks arrive one at a time and the host's tiles are shown as they are.
  type Tile = FeedItem & { jump?: number };
  const KEEP = 24;
  let ibdTiles = $state<Tile[]>([]);
  let ibdTip = -1;
  let ibdRpc = "";
  $effect(() => {
    // One run per status poll (each poll is a new snapshot object), also when nothing has changed.
    const snap = ui.snap;
    untrack(() => {
      const feed = snap.feed || [];
      const head = feed[0];
      if (!snap.ibd || !head) {
        if (ibdTiles.length) ibdTiles = [];
        ibdTip = -1;
        return;
      }
      if (snap.rpc_addr !== ibdRpc || ibdTiles.length === 0 || head.end < ibdTip) {
        // First poll of the sync, another node, or the tip went back (restart, reorg): start from the host's newest tile.
        ibdRpc = snap.rpc_addr;
        ibdTiles = [head];
        ibdTip = head.end;
        return;
      }
      if (head.end > ibdTip) {
        const jump = head.end - ibdTip;
        ibdTiles = [
          { kind: "block", start: head.end, end: head.end, label: String(head.end), key: `ibd:${head.end}`, jump },
          ...ibdTiles,
        ].slice(0, KEEP);
        ibdTip = head.end;
      }
    });
  });
  const source = $derived<Tile[]>(s.ibd && ibdTiles.length ? ibdTiles : s.feed || []);
  const pack = $derived(source.slice(0, visible + 1));
  const newestKey = $derived(pack[0]?.key ?? "");
  const waiting = $derived(!!s.feed_waiting);

  $effect(() => {
    const el = stage;
    if (!el) return;
    const fit = () => {
      const w = el.clientWidth;
      // Block size follows window height (the size it has always had);
      // wider windows fit more blocks instead of bigger ones.
      // Below 900px tall they shrink faster so the sync card above keeps its room.
      const h = window.innerHeight;
      const target = Math.max(72, h * 0.185 - Math.max(0, 900 - h) * 0.35);
      const n = Math.max(MIN_VISIBLE, Math.round((w - PEEK * target) / (target + GAP)));
      // Resize slightly so n blocks + the half block fill the width exactly.
      visible = n;
      cubePx = Math.max(56, Math.floor((w - n * GAP) / (n + PEEK)));
    };
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    window.addEventListener("resize", fit);
    fit();
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", fit);
    };
  });

  type Slot =
    | { empty: true; key: string }
    | { empty: false; key: string; item: Tile };

  // Oldest on the left, newest on the right. Slot 0 is the half block fading out,
  // slot 1 is dimmed a little so the fade reads left to right. Empty blocks pad
  // the left until real blocks arrive and push them out.
  const slotsList = $derived.by((): Slot[] => {
    const empties = visible + 1 - pack.length;
    const out: Slot[] = [];
    for (let i = 0; i < empties; i++) {
      out.push({ empty: true, key: `empty:${i}` });
    }
    for (const item of [...pack].reverse()) {
      out.push({ empty: false, key: item.key, item });
    }
    return out;
  });

  // Slide blocks left when a new one arrives. Right edges line up, so a block
  // moving into the half slot keeps its visible half in place.
  function roll(node: Element, { from, to }: { from: DOMRect; to: DOMRect }) {
    const dx = from.right - to.right;
    if (!dx) return { duration: 0 };
    return {
      duration: 650,
      easing: cubicOut,
      css: (_t: number, u: number) => `transform: translateX(${u * dx}px)`,
    };
  }

  // The block that drops off the left end slides a bit further and fades away.
  function drop(_node: Element) {
    return {
      duration: 650,
      easing: cubicOut,
      css: (t: number, u: number) => `opacity: ${t * 0.35}; transform: translateX(${-u * cubePx * 0.5}px)`,
    };
  }

  $effect(() => {
    if (s.rpc_addr !== lastRpc) {
      lastRpc = s.rpc_addr;
      known = new Set();
    }
    const next = new Set(pack.map((i) => i.key));
    const t = setTimeout(() => {
      known = next;
    }, 400);
    return () => clearTimeout(t);
  });
</script>

<article
  class="blocks-card panel flex min-w-0 flex-col overflow-hidden px-5 py-2.5 sm:px-6"
  style="--cube:{cubePx}px; --gap:{GAP}px; --peek:{PEEK}"
>
  <div class="mb-0.5 flex shrink-0 items-center justify-between gap-3">
    <h2 class="flex items-center gap-2 text-[0.9625rem] font-medium text-cream">
      <Icon name="cube" class="h-[1.1rem] w-[1.1rem] text-muted" />
      Latest Blocks
    </h2>
    <span class="flex items-center gap-2 text-[0.825rem] font-medium tracking-wide text-muted uppercase">
      <Light
        class="!h-[0.55rem] !w-[0.55rem]"
        health={waiting ? (s.health === "dead" ? "dead" : "heal") : "good"}
      />
      {waiting ? "Waiting" : "Live"}
    </span>
  </div>

  <ol class="block-stage" bind:this={stage}>
    {#each slotsList as slot, i (slot.key)}
      <li
        class="block-slot {i === 0 ? 'is-leaving' : ''} {i === 1 ? 'is-fading' : ''}"
        animate:roll
        out:drop
      >
        {#if slot.empty}
          <BlockCube empty leaving={i === 0} flow={pack.length === 0 && i === slotsList.length - 1} />
        {:else}
          {#if slot.key === newestKey}
            <span class="newest-tag">Newest</span>
          {/if}
          <button
            type="button"
            class="cube-btn"
            aria-label={`Inspect block ${slot.item.end}`}
            onclick={() => inspectHeight(slot.item.end)}
          >
            <BlockCube
              item={slot.item}
              leaving={i === 0}
              newest={slot.key === newestKey}
              flow={slot.key === newestKey}
              fresh={i > 0 && !known.has(slot.item.key)}
              jump={slot.item.jump ?? 0}
            />
          </button>
        {/if}
      </li>
    {/each}
  </ol>
  <div class="blocks-lift" aria-hidden="true">
    <div class="flow-arrow">
      <svg viewBox="0 0 120 16" preserveAspectRatio="none" fill="none">
        <path d="M118 8H4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" vector-effect="non-scaling-stroke" />
        <path d="M11 2 3 8l8 6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
      </svg>
    </div>
  </div>

  {#if selectedHeight !== null}
    <div class="inspector" role="region" aria-label={`Block ${selectedHeight} details`}>
      <div class="insp-head">
        <strong>Block #{fmt(selectedHeight)}</strong>
        <div class="flex items-center gap-2">
          {#if selectedHeight > 0}
            <button type="button" class="ui-btn-ghost text-xs" onclick={() => inspectHeight((selectedHeight ?? 1) - 1)}>Prev</button>
          {/if}
          {#if s.local_height > (selectedHeight ?? 0)}
            <button type="button" class="ui-btn-ghost text-xs" onclick={() => inspectHeight((selectedHeight ?? 0) + 1)}>Next</button>
          {/if}
          <button type="button" class="ui-btn-ghost text-xs" onclick={closeInspector}>Close</button>
        </div>
      </div>
      {#if blockLoading}
        <p class="ui-note mt-2">Loading block details…</p>
      {:else if blockErr}
        <p class="ui-note ui-bad mt-2">{blockErr}</p>
      {:else if blockInfo}
        <dl class="insp-grid">
          <div class="insp-wide">
            <dt>Hash</dt>
            <dd class="flex items-center gap-2 font-mono text-xs break-all">
              <span>{blockInfo.hash}</span>
              <button type="button" class="ui-btn-ghost text-xs shrink-0" onclick={() => copyHash(blockInfo!.hash)}>
                {hashCopied ? "Copied" : "Copy"}
              </button>
            </dd>
          </div>
          <div><dt>Time</dt><dd>{blockInfo.time ? new Date(blockInfo.time * 1000).toLocaleString() : "—"}</dd></div>
          <div><dt>Transactions</dt><dd>{blockInfo.n_tx != null ? fmt(blockInfo.n_tx) : "—"}</dd></div>
          <div><dt>Size</dt><dd>{blockInfo.size != null ? fmtBytes(blockInfo.size) : blockInfo.pruned_body ? "Pruned" : "—"}</dd></div>
          <div><dt>Weight</dt><dd>{blockInfo.weight != null ? `${fmt(blockInfo.weight)} WU` : "—"}</dd></div>
          <div><dt>Confirmations</dt><dd>{blockInfo.confirmations != null ? fmt(blockInfo.confirmations) : "—"}</dd></div>
          <div><dt>Nonce</dt><dd class="font-mono">{blockInfo.nonce != null ? blockInfo.nonce : "—"}</dd></div>
        </dl>
      {/if}
    </div>
  {/if}
</article>

<style>
  .cube-btn {
    padding: 0;
    border: 0;
    background: transparent;
    cursor: pointer;
    text-align: left;
  }
  .cube-btn:focus-visible {
    outline: 2px solid var(--color-orange);
    outline-offset: 4px;
    border-radius: 6px;
  }
  .inspector {
    margin-top: 0.5rem;
    padding-top: 0.85rem;
    border-top: 1px solid var(--color-line);
  }
  .insp-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    color: var(--color-cream);
  }
  .insp-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.5rem 1.25rem;
    margin-top: 0.65rem;
    font-size: 0.88rem;
  }
  @media (min-width: 768px) {
    .insp-grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
  .insp-wide {
    grid-column: 1 / -1;
  }
  .insp-grid dt {
    color: var(--color-muted);
    font-size: 0.78rem;
  }
  .insp-grid dd {
    color: var(--color-cream);
  }
  .blocks-card {
    flex: 0 0 auto;
  }
  .block-stage {
    display: flex;
    flex: 0 0 auto;
    height: calc(var(--cube) + 0.9rem);
    /* Room above the blocks for the "Newest" label. */
    margin-top: calc(var(--cube) * 0.1 + 1.55rem);
    align-items: flex-start;
    justify-content: flex-start;
    gap: var(--gap);
    overflow: visible;
  }
  /* Below the floor shadows: a fixed arrow under the newest slot. */
  .blocks-lift {
    display: flex;
    flex: 0 0 auto;
    justify-content: flex-end;
    padding: 2.15rem 0 0.7rem;
  }
  .flow-arrow {
    display: flex;
    width: var(--cube);
    /* Skip the cube's depth side so the arrow centers under the front face. */
    padding-right: clamp(10px, calc(var(--cube) * 0.08), 16px);
    justify-content: center;
    color: rgb(247 147 26 / 0.75);
  }
  .flow-arrow svg {
    width: 62%;
    height: 0.9rem;
  }
  .block-slot {
    position: relative;
    display: flex;
    flex: 0 0 auto;
    align-items: center;
    justify-content: center;
  }
  .block-slot :global(.iso) {
    width: var(--cube);
  }
  .block-slot {
    transition: opacity 0.65s ease;
  }
  /* Half block on the far left: only its right half shows, fading into the card. */
  .block-slot.is-leaving {
    width: calc(var(--cube) * var(--peek));
    justify-content: flex-end;
    overflow: hidden;
    opacity: 0.55;
    mask-image: linear-gradient(90deg, transparent 0%, rgb(0 0 0 / 0.35) 35%, #000 100%);
    -webkit-mask-image: linear-gradient(90deg, transparent 0%, rgb(0 0 0 / 0.35) 35%, #000 100%);
    pointer-events: none;
  }
  .block-slot.is-leaving :global(.iso) {
    flex-shrink: 0;
    width: var(--cube);
  }
  .newest-tag {
    position: absolute;
    bottom: calc(100% + 0.65rem);
    /* Centered over the whole block, including its 3D side. */
    left: 0;
    right: 0;
    z-index: 4;
    text-align: center;
    font-size: 0.8rem;
    font-weight: 600;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    color: #fff;
    pointer-events: none;
    animation: tag-in 0.4s ease-out;
  }
  @keyframes tag-in {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
  /* Next block in is part-way through the same fade. */
  .block-slot.is-fading {
    opacity: 0.82;
  }
</style>
