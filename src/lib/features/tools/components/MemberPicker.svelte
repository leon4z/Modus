<script>
  // Purpose: Choose one member of an agent that has several.
  import { t } from "$lib/shared/i18n/index.js";
  import { chosenMembers, shownMember } from "../stores/tools.js";

  /** @type {{ agent: any, disabled?: boolean }} */
  let { agent, disabled = false } = $props();

  let members = $derived(agent?.members || []);
</script>

{#if members.length > 1}
  <select
    class="select-field member-picker"
    aria-label={$t("tools.member.choose")}
    {disabled}
    value={shownMember(agent, $chosenMembers)}
    onchange={(event) => chosenMembers.update((chosen) => ({ ...chosen, [agent.id]: event.currentTarget.value }))}
  >
    {#each members as member (member.address)}
      <option value={member.address}>{member.is_agent ? $t("tools.member.default") : member.name}</option>
    {/each}
  </select>
{/if}

<style>
  .member-picker { width: auto; max-width: 220px; }
</style>
