<script>
  // Purpose: Stand in for a picture with the first letter of a name. The same name always has the same color.

  /** `seed` picks the color when the name on screen can change. @type {{ name: string, seed?: string, size?: 34 | 36 | 56, round?: boolean }} */
  let { name, seed = name, size = 34, round = false } = $props();

  const TINTS = ["#3b82f6", "#db2777", "#7c5cf0", "#16a34a", "#ea7317", "#0d9aa8", "#b98500"];

  let tint = $derived(TINTS[[...seed].reduce((sum, letter) => sum + letter.charCodeAt(0), 0) % TINTS.length]);
  let letter = $derived((name.match(/[\p{L}\p{N}]/u)?.[0] || [...name][0] || "").toUpperCase());
</script>

<span class="mark" class:round class:large={size === 56} style:--tint={tint} style:width="{size}px" style:height="{size}px" aria-hidden="true">{letter}</span>

<style>
  .mark {
    display: inline-flex; flex: none; align-items: center; justify-content: center; border-radius: 9px; font-size: 14px; font-weight: 600;
    background: color-mix(in srgb, var(--tint) 15%, transparent); color: color-mix(in srgb, var(--tint) 78%, var(--color-text-main));
  }
  .large { border-radius: 14px; font-size: 22px; }
  .round { border-radius: 50%; }
</style>
