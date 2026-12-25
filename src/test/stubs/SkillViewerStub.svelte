<script>
  let { skill = null, onChanged = () => {}, onClose = () => {} } = $props();

  function triggerChanged() {
    if (!skill?.name) return;
    onChanged({
      ...skill,
      path: skill.path || `/stub/${skill.name}`,
      tool_statuses: skill.tool_statuses || skill.toolStatuses || [],
    });
  }
</script>

{#if skill}
  <div data-testid="skill-viewer-stub" data-skill-path={skill.path || ""}>Viewing {skill.display_name || skill.name}</div>
  <button type="button" data-testid="skill-viewer-stub-change" onclick={triggerChanged} hidden>change</button>
  <button type="button" data-testid="skill-viewer-stub-close" onclick={() => onClose()} hidden>close</button>
  <button type="button" data-testid="skill-viewer-stub-remove" onclick={() => { onClose(); onChanged(); }} hidden>remove</button>
{/if}
