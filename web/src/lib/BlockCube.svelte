<script lang="ts">
  import { fmt } from "./format";
  import type { FeedItem } from "./types";

  let {
    item = null,
    newest = false,
    selected = false,
    empty = false,
    flow = false,
    jump = 0,
  }: {
    item?: FeedItem | null;
    newest?: boolean;
    selected?: boolean;
    empty?: boolean;
    flow?: boolean;
    /** Blocks the tip moved since the previous tile (first sync): a small "+N" pill when more than 1. */
    jump?: number;
  } = $props();

  const chunk = $derived(!!item && item.kind === "chunk" && item.start !== item.end);
</script>

<div
  class="iso {newest ? 'is-new' : ''} {selected ? 'is-selected' : ''} {chunk && !newest ? 'is-chunk' : ''} {empty
    ? 'is-empty'
    : ''}"
  aria-hidden={empty}
>
  <div class="iso-cube">
    <div class="iso-face iso-top"></div>
    <div class="iso-face iso-right"></div>
    <div class="iso-face iso-front">
      {#if item && !empty}
        <span class="iso-kind {newest ? 'is-tip' : ''}">
          {#if newest}
            Tip
          {:else if chunk}
            Sync
          {:else}
            Block
          {/if}
        </span>

        {#if chunk}
          <span class="iso-range">
            <span>{fmt(item.start)}</span>
            <span class="iso-dash">–</span>
            <span>{fmt(item.end)}</span>
          </span>
        {:else}
          <span class="iso-height">{fmt(item.end)}</span>
        {/if}

        {#if jump > 1}
          <small class="iso-jump" title="The tip moved by {jump} blocks since the last tile">+{fmt(jump)}</small>
        {:else if selected}
          <small class="iso-meta">Open</small>
        {/if}
      {/if}
    </div>
    {#if flow}
      <svg class="iso-flow" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
        <g>
          <path class="f3" d="M 99.4 50 L 99.4 1.1 L 0.6 1.1 L 0.6 50" />
          <path class="f2" d="M 99.4 50 L 99.4 1.1 L 0.6 1.1 L 0.6 50" />
          <path class="f1" d="M 99.4 50 L 99.4 1.1 L 0.6 1.1 L 0.6 50" />
          <path class="f0" d="M 99.4 50 L 99.4 1.1 L 0.6 1.1 L 0.6 50" />
        </g>
        <g>
          <path class="f3" d="M 99.4 50 L 99.4 98.9 L 0.6 98.9 L 0.6 50" />
          <path class="f2" d="M 99.4 50 L 99.4 98.9 L 0.6 98.9 L 0.6 50" />
          <path class="f1" d="M 99.4 50 L 99.4 98.9 L 0.6 98.9 L 0.6 50" />
          <path class="f0" d="M 99.4 50 L 99.4 98.9 L 0.6 98.9 L 0.6 50" />
        </g>
      </svg>
    {/if}
  </div>
</div>

<style>
  .iso-kind {
    font-size: 0.62rem;
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    color: var(--color-faint);
    line-height: 1;
  }
  .iso-kind.is-tip {
    border-radius: 999px;
    padding: 0.14rem 0.48rem;
    background: rgb(26 18 8 / 0.18);
    color: var(--color-cube-ink);
  }
  .iso-height {
    font-size: clamp(0.76rem, 1.05vw, 0.96rem);
    font-weight: 600;
    letter-spacing: -0.01em;
    line-height: 1.15;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .iso-range {
    display: flex;
    flex-direction: column;
    align-items: center;
    font-size: clamp(0.66rem, 0.85vw, 0.78rem);
    font-weight: 600;
    line-height: 1.05;
  }
  .iso-jump {
    border: 1px solid rgb(247 147 26 / 0.45);
    border-radius: 999px;
    padding: 0.06rem 0.45rem;
    font-size: 0.62rem;
    font-weight: 600;
    letter-spacing: 0.03em;
    line-height: 1.25;
    color: var(--color-orange);
    background: rgb(247 147 26 / 0.12);
  }
  :global(.iso.is-new) .iso-jump {
    border-color: rgb(26 18 8 / 0.35);
    color: var(--color-cube-ink);
    background: rgb(255 255 255 / 0.25);
  }
  .iso-meta {
    font-size: 0.6rem;
    font-weight: 600;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--color-orange);
    opacity: 0.9;
  }
  :global(.iso.is-new) .iso-meta {
    color: var(--color-cube-ink);
    opacity: 0.8;
  }
</style>
