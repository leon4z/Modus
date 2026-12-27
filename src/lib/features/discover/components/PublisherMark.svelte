<script>
  // Purpose: Stand in for a photo or logo, which belong to their owners, with the first letter of the name.

  /** @type {{ publisher: { id: string, name: string, kind: string }, large?: boolean }} */
  let { publisher, large = false } = $props();

  const TINTS = ["#3b82f6", "#db2777", "#7c5cf0", "#16a34a", "#ea7317", "#0d9aa8", "#b98500"];

  let tint = $derived(TINTS[[...publisher.id].reduce((sum, letter) => sum + letter.charCodeAt(0), 0) % TINTS.length]);
</script>

<span class="mark" class:person={publisher.kind === "person"} class:large style:--tint={tint} aria-hidden="true">{[...publisher.name][0].toUpperCase()}</span>

<style>
  .mark {
    display: inline-flex; flex: none; align-items: center; justify-content: center; width: 36px; height: 36px; border-radius: 9px; font-size: 14px; font-weight: 600;
    background: color-mix(in srgb, var(--tint) 15%, transparent); color: color-mix(in srgb, var(--tint) 78%, var(--color-text-main));
  }
  .person { border-radius: 50%; }
  .large { width: 56px; height: 56px; border-radius: 14px; font-size: 22px; }
  .large.person { border-radius: 50%; }
</style>
