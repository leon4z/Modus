<script>
  import "../app.css";
  import { applicationName } from "$lib/shared/i18n/index.js";
  import { onMount } from "svelte";
  import { applyThemePreference, watchSystemThemePreference } from "$lib/app/themePreference.js";
  import { theme } from "$lib/features/tools/index.js";
  let { children } = $props();

  $effect(() => {
    applyThemePreference($theme);
  });

  onMount(() => watchSystemThemePreference(theme));
</script>

<svelte:head><title>{applicationName()}</title></svelte:head>

{@render children()}
