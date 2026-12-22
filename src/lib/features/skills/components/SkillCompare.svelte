<script>
  import { ChevronDown, X } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import { listSkillFiles, readSkillFile, diffSkillText } from "../api/skills.js";
  /** @type {{sources:any[], initial:string, onClose:()=>void}} */
  let { sources, initial, onClose } = $props();
  let left = $state("");
  let right = $state("");
  let first = $derived(left || sources.find(s => s.key === initial)?.path || sources[0]?.path);
  let second = $derived(right || sources.find(s => s.path !== first)?.path);
  let files = $state(/** @type {string[]} */ ([]));
  let selected = $state("");
  let states = $state(/** @type {Record<string,string>} */ ({}));
  let diff = $state("");
  let error = $state("");
  $effect(() => {
    const a = first, b = second;
    let stale = false;
    files = []; states = {}; selected = ""; error = "";
    async function scan() {
      const trees = await Promise.all([listSkillFiles(a), listSkillFiles(b)]);
      if (stale) return;
      const [l,r] = trees.map(tree => new Set(/** @type {string[]} */ (tree.filter((/** @type {any} */ f) => !f.is_dir).map((/** @type {any} */ f) => f.relative_path))));
      const names = [...new Set([...l, ...r])]
        .filter(name => name.split("/").pop() !== ".DS_Store")
        .sort();
      files = names;
      selected = names.includes("SKILL.md") ? "SKILL.md" : names[0] || "";
      for (const name of names) {
        if (stale) return;
        if (!l.has(name) || !r.has(name)) { states[name] = l.has(name) ? "left" : "right"; continue; }
        try {
          const [x,y] = await Promise.all([readSkillFile(a,name),readSkillFile(b,name)]);
          if (!stale) states[name] = x === y ? "equal" : "different";
        } catch { if (!stale) states[name] = "unreadable"; }
      }
    }
    scan().catch(e => { if (!stale) error = String(e); });
    return () => { stale = true; };
  });
  $effect(() => {
    const file = selected, status = states[file], a = first, b = second;
    let stale = false;
    diff = "";
    if (!file || !status || status === "equal" || status === "unreadable") return;
    Promise.all([status === "right" ? "" : readSkillFile(a,file), status === "left" ? "" : readSkillFile(b,file)])
      .then(([x,y]) => diffSkillText(x,y)).then(result => { if (!stale) diff = result; })
      .catch(() => { if (!stale) states[file] = "unreadable"; });
    return () => { stale = true; };
  });
</script>
<div class="veil" role="dialog" aria-modal="true" aria-label={$t("skills.ui.compare")}>
  <section>
    <header>
      <strong>{$t("skills.ui.compare")}</strong>
      <button class="close" onclick={onClose} aria-label={$t("skills.viewer.close")} title={$t("skills.viewer.close")}>
        <X size={18} />
      </button>
    </header>
    <div class="selectors">
      {#each [first, second] as path, index}
        <div class="picker">
          <select aria-label={$t(index === 0 ? "skills.ui.left_source" : "skills.ui.right_source")}
            title={path} value={path}
            onchange={e => {
              if (index === 0) left = e.currentTarget.value;
              else right = e.currentTarget.value;
            }}>
            {#each sources as s}
              <option disabled={s.path === (index === 0 ? second : first)} value={s.path}>{s.label} · {s.path}</option>
            {/each}
          </select>
          <ChevronDown size={14} aria-hidden="true" />
        </div>
      {/each}
    </div>
    <main>
      <nav>{#each files as file}
        <button class:active={selected === file} onclick={() => selected = file}>{file}<small>{states[file] ? $t("skills.ui." + states[file]) : "…"}</small></button>
      {/each}</nav>
      <article>{#if error}{error}{:else if diff}{#each diff.split("\n") as line}<pre class:plus={line.startsWith("+")} class:minus={line.startsWith("-")}>{line}</pre>{/each}
        {:else}{states[selected] ? $t("skills.ui." + states[selected]) : "…"}{/if}</article>
    </main>
  </section>
</div>
<style>
  .veil { position:fixed; inset:0; z-index:5000; display:grid; place-items:center; background: var(--overlay-bg) }
  section {
    box-sizing: border-box;
    width: min(960px, 90vw);
    height: 76vh;
    padding: 18px;
    background: var(--bg-modal);
    border-radius: var(--radius-window);
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto auto minmax(0, 1fr);
    gap: 14px;
    font-size: 13px;
    color: var(--color-text-main);
    box-shadow: var(--shadow-modal);
  }
  header { display: flex; justify-content: space-between; align-items: center; }
  button, select {
    box-sizing: border-box;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: inherit;
    padding: 8px;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .close { display: grid; place-items: center; color: var(--color-text-muted); }
  .selectors { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }
  .picker { position: relative; min-width: 0; }
  select {
    appearance: none;
    width: 100%;
    min-width: 0;
    padding: 8px 32px 8px 10px;
    border: 1px solid var(--border-color);
    background: var(--bg-subtle);
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .picker :global(svg) {
    position: absolute;
    pointer-events: none;
    right: 10px;
    top: 50%;
    transform: translateY(-50%);
    color: var(--color-text-muted);
  }
  main { display: grid; grid-template-columns: 25% minmax(0, 1fr); min-height: 0; gap: 12px; }
  nav, article { min-width: 0; min-height: 0; overflow: auto; overscroll-behavior: contain; }
  @media (max-width: 720px) {
    .selectors { grid-template-columns: minmax(0, 1fr); }
    section { padding: 12px; gap: 10px; height: 88vh; }
  }
  nav button { display:block; width:100%; background:none; overflow-wrap:anywhere }
  small { display:block; color:var(--color-text-muted) }
  button.active,button:hover { background:var(--bg-subtle) }
  pre { margin:0; white-space:pre-wrap; overflow-wrap:anywhere; font:12px/1.65 var(--font-mono) }
  .plus { background: color-mix(in srgb, var(--color-success) 18%, transparent) }
  .minus { background: color-mix(in srgb, var(--color-danger) 18%, transparent) }
</style>
