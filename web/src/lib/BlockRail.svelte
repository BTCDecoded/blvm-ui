<script lang="ts">
  import { untrack } from "svelte";
  import { fetchBlock } from "./api";
  import BlockCube from "./BlockCube.svelte";
  import { fmt } from "./format";
  import Icon from "./Icon.svelte";
  import Light from "./Light.svelte";
  import { fmtBytes } from "./networks";
  import { ui } from "./status.svelte";
  import type { BlockInfo, FeedItem } from "./types";

  const s = $derived(ui.snap);

  // Block inspector drawer state.
  let selectedHeight = $state<number | null>(null);
  let blockInfo = $state<BlockInfo | null>(null);
  let blockLoading = $state(false);
  let blockErr = $state("");
  let hashCopied = $state(false);
  let inspectSeq = 0;
  let seenInspectorRpc = "";

  $effect(() => {
    const addr = s.rpc_addr || "";
    if (!seenInspectorRpc) {
      seenInspectorRpc = addr;
      return;
    }
    if (addr !== seenInspectorRpc) {
      seenInspectorRpc = addr;
      closeInspector();
    }
  });

  async function inspectHeight(height: number) {
    if (selectedHeight === height && blockInfo && !blockLoading) {
      closeInspector();
      return;
    }
    const seq = ++inspectSeq;
    selectedHeight = height;
    blockLoading = true;
    blockErr = "";
    hashCopied = false;
    try {
      const info = await fetchBlock({ height });
      if (seq !== inspectSeq) return;
      blockInfo = info;
    } catch (e) {
      if (seq !== inspectSeq) return;
      blockInfo = null;
      blockErr = e instanceof Error ? e.message : `Could not load block ${height}.`;
    } finally {
      if (seq === inspectSeq) blockLoading = false;
    }
  }

  function closeInspector() {
    inspectSeq += 1;
    selectedHeight = null;
    blockInfo = null;
    blockErr = "";
    blockLoading = false;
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

  type Tile = FeedItem & { jump?: number; stableKey: string };
  const KEEP = 24;
  const MIN_VISIBLE = 3;
  const MAX_VISIBLE = 10;
  const MIN_CONN = 20;
  const RIGHT_BEVEL_PAD = 12;

  function stableKey(item: FeedItem): string {
    return item.kind === "chunk" && item.start !== item.end
      ? `range:${item.start}:${item.end}`
      : `h:${item.end}`;
  }

  function toTile(item: FeedItem, jump?: number): Tile {
    return { ...item, stableKey: stableKey(item), ...(jump ? { jump } : {}) };
  }

  // Resolution-aware tile height derived strictly from viewport height — never from container width.
  // Keeping card height independent of width eliminates the ResizeObserver <-> scrollbar flicker loop.
  function tileSizeForHeight(h: number): number {
    if (h >= 1120) return 126;
    if (h >= 900) return 114;
    if (h >= 760) return 102;
    return 90;
  }

  let viewport = $state<HTMLDivElement | undefined>();
  let tilePx = $state(114);
  let visible = $state(6);
  let connPx = $state(28);

  $effect(() => {
    const el = viewport;
    if (!el) return;
    const fit = () => {
      const nextTile = tileSizeForHeight(window.innerHeight);
      const w = el.clientWidth;
      const n = Math.max(
        MIN_VISIBLE,
        Math.min(MAX_VISIBLE, Math.floor((w - RIGHT_BEVEL_PAD + MIN_CONN) / (nextTile + MIN_CONN))),
      );
      const nextConn =
        n > 1 ? Math.max(MIN_CONN, Math.floor((w - RIGHT_BEVEL_PAD - n * nextTile) / (n - 1))) : MIN_CONN;
      tilePx = nextTile;
      visible = n;
      connPx = nextConn;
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

  // During IBD, keep at most one new tile per status poll with a "+N" jump badge, using the same
  // stableKey format (`h:<height>`) as live mode so exiting IBD does not reset or flicker the rail.
  let ibdTiles = $state<Tile[]>([]);
  let ibdTip = -1;
  let ibdRpc = "";
  $effect(() => {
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
        ibdRpc = snap.rpc_addr;
        ibdTiles = [toTile(head)];
        ibdTip = head.end;
        return;
      }
      if (head.end > ibdTip) {
        const jump = head.end - ibdTip;
        const next: Tile = {
          kind: "block",
          start: head.end,
          end: head.end,
          label: String(head.end),
          key: `h:${head.end}`,
          stableKey: `h:${head.end}`,
          jump,
        };
        ibdTiles = [next, ...ibdTiles.filter((t) => t.stableKey !== next.stableKey)].slice(0, KEEP);
        ibdTip = head.end;
      }
    });
  });

  const source = $derived.by<Tile[]>(() => {
    if (s.ibd && ibdTiles.length) return ibdTiles;
    const seen = new Set<string>();
    const out: Tile[] = [];
    for (const item of s.feed || []) {
      const t = toTile(item);
      if (seen.has(t.stableKey)) continue;
      seen.add(t.stableKey);
      out.push(t);
    }
    return out;
  });

  const active = $derived(source.slice(0, visible));
  const newestKey = $derived(active[0]?.stableKey ?? "");
  const tipHeight = $derived(active[0]?.end ?? null);
  const waiting = $derived(!!s.feed_waiting);

  // Smooth clipped conveyor shift: when new block(s) arrive on the right, temporarily keep the
  // just-evicted oldest block(s) on the left of the right-aligned track, start shifted right by
  // `added * step`, then glide smoothly to `0` so old blocks fade gently out the left mask instead
  // of shooting out of flex flow.
  type Slot =
    | { empty: true; key: string }
    | { empty: false; key: string; item: Tile };

  let departing = $state<Slot[]>([]);
  let trackOffset = $state(0);
  let trackAnimating = $state(false);
  let lastRpc = "";
  let prevVisibleSlots: Slot[] = [];
  let animTimer: ReturnType<typeof setTimeout> | null = null;
  let raf1 = 0;
  let raf2 = 0;

  function buildSlots(list: Tile[], cap: number): Slot[] {
    const empties = Math.max(0, cap - list.length);
    const out: Slot[] = [];
    for (let i = 0; i < empties; i++) {
      out.push({ empty: true, key: `empty:${i}` });
    }
    for (const item of [...list].reverse()) {
      out.push({ empty: false, key: item.stableKey, item });
    }
    return out;
  }

  const baseSlots = $derived(buildSlots(active, visible));

  function clearMotion() {
    if (animTimer !== null) {
      clearTimeout(animTimer);
      animTimer = null;
    }
    if (raf1) {
      cancelAnimationFrame(raf1);
      raf1 = 0;
    }
    if (raf2) {
      cancelAnimationFrame(raf2);
      raf2 = 0;
    }
  }

  $effect(() => {
    const curr = baseSlots;
    const rpc = s.rpc_addr;
    const step = tilePx + connPx;

    untrack(() => {
      if (rpc !== lastRpc) {
        clearMotion();
        lastRpc = rpc;
        departing = [];
        trackOffset = 0;
        trackAnimating = false;
        prevVisibleSlots = curr;
        return;
      }

      const prevLast = prevVisibleSlots[prevVisibleSlots.length - 1];
      const currLast = curr[curr.length - 1];
      const reduced =
        typeof window !== "undefined" &&
        window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

      // Only glide when the viewport size stayed constant and 1..3 new real blocks entered at the right.
      if (
        !reduced &&
        prevVisibleSlots.length === curr.length &&
        prevLast &&
        currLast &&
        !prevLast.empty &&
        !currLast.empty &&
        prevLast.key !== currLast.key
      ) {
        const prevIdxInCurr = curr.findIndex((slot) => slot.key === prevLast.key);
        const added = prevIdxInCurr >= 0 ? curr.length - 1 - prevIdxInCurr : 0;

        if (added > 0 && added <= 3) {
          clearMotion();
          const evicted = prevVisibleSlots.slice(0, added).map((slot, idx) =>
            slot.empty ? { empty: true as const, key: `dep-empty:${Date.now()}:${idx}` } : slot,
          );
          departing = evicted;
          trackAnimating = false;
          trackOffset = added * step;

          raf1 = requestAnimationFrame(() => {
            raf2 = requestAnimationFrame(() => {
              trackAnimating = true;
              trackOffset = 0;
              animTimer = setTimeout(() => {
                trackAnimating = false;
                departing = [];
                animTimer = null;
              }, 440);
            });
          });
        }
      }

      prevVisibleSlots = curr;
    });
  });

  $effect(() => () => clearMotion());

  const renderSlots = $derived([...departing, ...baseSlots]);
  const isExiting = $derived(departing.length > 0);
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape" && selectedHeight !== null) closeInspector();
  }}
/>

<article
  class="blocks-card panel flex min-w-0 flex-col overflow-hidden px-5 py-3.5 sm:px-6"
  style="--tile:{tilePx}px; --conn:{connPx}px;"
>
  <div class="mb-2 flex shrink-0 items-center justify-between gap-3">
    <div class="flex min-w-0 items-center gap-2.5">
      <h2 class="flex items-center gap-2 text-[0.9625rem] font-medium text-cream">
        <Icon name="cube" class="h-[1.1rem] w-[1.1rem] text-muted" />
        Latest Blocks
      </h2>
      {#if tipHeight !== null}
        <span class="tip-chip font-mono">#{fmt(tipHeight)}</span>
      {/if}
    </div>
    <div class="flex items-center gap-3">
      <span class="hidden text-[0.78rem] text-faint md:inline">Click any block to inspect</span>
      <span class="flex items-center gap-2 text-[0.825rem] font-medium tracking-wide text-muted uppercase">
        <Light
          class="!h-[0.55rem] !w-[0.55rem]"
          health={waiting ? (s.health === "dead" ? "dead" : "heal") : "good"}
        />
        {waiting ? "Waiting" : "Live"}
      </span>
    </div>
  </div>

  <div class="block-viewport {isExiting ? 'has-fade' : ''}" bind:this={viewport}>
    <ol
      class="block-track {trackAnimating ? 'is-sliding' : ''}"
      style="transform: translate3d({trackOffset}px, 0, 0);"
    >
      {#each renderSlots as slot, i (slot.key)}
        <li class="block-entry">
          {#if i > 0}
            <span class="chain-link {!slot.empty && slot.key === newestKey ? 'is-tip-link' : ''}" aria-hidden="true">
              <span class="chain-dot"></span>
            </span>
          {/if}
          <div class="block-slot">
            {#if slot.empty}
              <BlockCube empty flow={active.length === 0 && i === renderSlots.length - 1} />
            {:else}
              <button
                type="button"
                class="cube-btn"
                aria-label={`Inspect block ${slot.item.end}`}
                aria-pressed={selectedHeight === slot.item.end}
                onclick={() => inspectHeight(slot.item.end)}
              >
                <BlockCube
                  item={slot.item}
                  newest={slot.key === newestKey}
                  selected={selectedHeight === slot.item.end}
                  flow={slot.key === newestKey}
                  jump={slot.item.jump ?? 0}
                />
              </button>
            {/if}
          </div>
        </li>
      {/each}
    </ol>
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
  .blocks-card {
    flex: 0 0 auto;
  }
  .tip-chip {
    border: 1px solid rgb(247 147 26 / 0.28);
    border-radius: 999px;
    padding: 0.1rem 0.55rem;
    font-size: 0.78rem;
    color: var(--color-orange);
    background: rgb(247 147 26 / 0.08);
  }
  .block-viewport {
    position: relative;
    width: 100%;
    height: calc(var(--tile) + 28px);
    overflow: hidden;
    contain: layout paint;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    padding: 10px 10px 16px 0;
    box-sizing: border-box;
  }
  .block-viewport.has-fade {
    mask-image: linear-gradient(90deg, transparent 0%, rgb(0 0 0 / 0.85) 28px, #000 56px, #000 100%);
    -webkit-mask-image: linear-gradient(90deg, transparent 0%, rgb(0 0 0 / 0.85) 28px, #000 56px, #000 100%);
  }
  .block-track {
    display: flex;
    flex: 0 0 auto;
    flex-wrap: nowrap;
    align-items: center;
    justify-content: flex-end;
    margin: 0;
    padding: 0;
    list-style: none;
    will-change: transform;
  }
  .block-track.is-sliding {
    transition: transform 0.42s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .block-entry {
    display: flex;
    flex: 0 0 auto;
    align-items: center;
  }
  .chain-link {
    position: relative;
    display: flex;
    flex: 0 0 auto;
    width: var(--conn);
    height: 14px;
    align-items: center;
    justify-content: center;
  }
  .chain-link::before {
    content: "";
    position: absolute;
    left: 2px;
    right: 2px;
    top: 50%;
    height: 1px;
    background: linear-gradient(90deg, rgb(240 230 208 / 0.12), rgb(240 230 208 / 0.24), rgb(240 230 208 / 0.12));
  }
  .chain-link.is-tip-link::before {
    background: linear-gradient(90deg, rgb(240 230 208 / 0.2), rgb(247 147 26 / 0.65));
  }
  .chain-dot {
    position: relative;
    z-index: 1;
    width: 4px;
    height: 4px;
    border-radius: 999px;
    background: rgb(240 230 208 / 0.35);
  }
  .chain-link.is-tip-link .chain-dot {
    background: var(--color-orange);
    box-shadow: 0 0 6px rgb(247 147 26 / 0.65);
  }
  .block-slot {
    position: relative;
    display: flex;
    flex: 0 0 auto;
    width: var(--tile);
    align-items: center;
    justify-content: center;
  }
  .cube-btn {
    display: block;
    width: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    cursor: pointer;
    text-align: left;
  }
  .cube-btn:focus-visible {
    outline: 2px solid var(--color-orange);
    outline-offset: 4px;
    border-radius: 4px;
  }
  .inspector {
    margin-top: 0.45rem;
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
  @media (prefers-reduced-motion: reduce) {
    .block-track.is-sliding {
      transition: none;
    }
  }
</style>
