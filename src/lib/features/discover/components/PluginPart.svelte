<script>
  // Purpose: Read one thing a plugin brings, such as a skill or the setup of a server.
  import { Blocks } from "lucide-svelte";
  import { untrack } from "svelte";
  import DetailDialog from "$lib/shared/components/DetailDialog.svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import FilesView from "./FilesView.svelte";
  import { readPluginFile } from "../api/discover.js";
  import { pluginErrorKey } from "../domain/plugins.js";

  /** @type {{ agent: string, agentName: string, plugin: any, part: import("../domain/plugins.js").PluginPart, onClose: () => void }} */
  let { agent, agentName, plugin, part, onClose } = $props();

  let files = $derived((part.config ? [`${part.name}.json`] : part.files).map((path) => ({ path })));
  let file = $state(untrack(() => (files.find(({ path }) => path === "SKILL.md") || files[0]).path));

  /** @param {string} path */
  async function read(path) {
    return part.config || readPluginFile(agent, plugin.name, [part.folder, path].filter(Boolean).join("/"));
  }
</script>

<DetailDialog title={part.name} subtitle={plugin.title} {onClose}>
  {#snippet icon()}<Blocks size={18} strokeWidth={1.8} />{/snippet}
  <FilesView {files} bind:file {read} explain={(cause) => $t(pluginErrorKey(cause), { err: String(cause), agent: agentName })} />
</DetailDialog>
