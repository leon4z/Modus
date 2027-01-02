# Agents

[简体中文](./agents.zh-CN.md)

See which rules, Skills, MCP servers, hooks and plugins an agent can use, and why others are not available. Edit its config files here too. For an agent you added yourself, only the config files are listed, because Modus does not know its loading rules.

## Choose a member

If Hermes Agent has several profiles or OpenClaw several agents, choose one of these members from the menu next to the agents. The page then shows its rules, Skills and everything else. Each Hermes profile has its own MCP servers, hooks, plugins and configuration. OpenClaw agents share theirs, and a change to an item marked **All members** applies to each of them.

## Choose a project

Without a project, the page shows what works everywhere. Choose a project to add its own rules, Skills and MCP servers, along with anything from the folders above it. The menu starts with projects you opened here recently, then groups the rest by folder. Search by name or path, or use **Choose Folder…** for any other folder.

## Read the results

**Needs attention** comes first when something is wrong with this agent, with the same number and buttons as on [Home](./dashboard.md). It covers what works everywhere, not the chosen project. A Skill marked **Other versions** has copies with different content elsewhere. Select the label to compare them.

- **Labels** show where each item comes from: Personal, Shared, Project, Parent folder, Plugin or Built-in.
- **Hooks** lists what an agent runs by itself, and when. The app or script behind it is the title if the command makes that clear, and hooks of the same one share a row. Modus never runs them. It points out scripts that are missing or cannot run, and commands that repeat. The list hides keys and full web addresses. Select a hook to read it exactly as saved. **Delete** in that window removes your own hook after you confirm, together with the others that share its row. The file is backed up first, and scripts are not deleted. If another app added the hook, that app may write it again. A hook of Hermes Agent or OpenClaw that has its own folder goes to the Trash. Hooks of a project or a plugin, or in a file reached through a symlink, cannot be deleted here, and one that Grok Build takes from Claude Code is deleted on the page of Claude Code.
- **Plugins** lists each plugin and what it adds. Select one to unfold its Skills, MCP servers and hooks. They count in the totals of the other sections but are listed only here. You can read what a plugin that is off contains, but it does not count. **Uninstall** at the end removes the whole plugin with the agent's own command, after you confirm. What a plugin brings cannot be deleted one by one. A file or folder you put into the plugin folder of Grok Build, OpenCode or Pi Agent yourself has **Delete plugin** instead, which moves it to the Trash. Both are missing when Modus cannot remove a plugin, for example when it comes with the agent, your account or a project. The commands of Antigravity, OpenClaw and Hermes Agent delete the files of a plugin for good, and Modus says so before you confirm. A section is left out when an agent has no such feature.
- **Manual only** means the agent will not choose the Skill on its own, but you can call it by name. **On demand** means the content loads when a matching file is used.
- **Asks first** marks project content the agent may ask you to trust or approve. Modus cannot always see your answer.
- **Config files** come last. They are the settings files of the agent itself, and always your own, even when a project is chosen.
- **Not available** folds away what the agent does not use in each section, such as a server waiting for approval, a plugin that is off, or a Skill in a folder the agent does not read. A label gives the reason. Point to it for the full explanation. What you may need to fix, such as a broken symlink or a missing script, has an orange label and stays in sight.
- Items without a label simply work. This means they are on in the settings, not that they are running, because Modus does not start them.
- **Unconfirmed** covers items Modus cannot check from this Mac, such as Skills and MCP connections in your account. Plugins from your ChatGPT account need you to be signed in to Codex.

Token counts are rough estimates for comparing sizes. For Claude Code, they do not include its built-in Skills.

Select a rule, Skill, MCP server or hook to read it over this page. Closing it brings you back to the same place. This also works for items that are not available, except broken symlinks. MCP servers and hooks show their settings exactly as saved, including keys, so take care when sharing your screen.

## Edit a rule or MCP server

Choose **Edit** to change your own rules and MCP servers, or those of a project and the folders above it. You stay on this page. Modus backs up the file first, and for an MCP server it changes only that entry. If the file has changed in the meantime, nothing is overwritten and your draft stays.

**Uninstall** removes one of your own MCP servers, after you confirm. Modus deletes only that entry and shows where the backup of the file is. If two sections of a file have a server with the same name, use the [MCP](./mcp.md) page.

Without an **Edit** button, the content is for reading only. This applies to plugins, built-in content, hooks, Skills of a project, and files a project links or imports from outside its folder. Use the menu at the top to show the file in Finder or open it in your text editor. For your own files, the menu also leads to the Rules or MCP page.

## Edit a config file

Select a file under **Config files** to read it in full, then choose **Edit**. The search button, or `⌘F`, finds text in the file. Modus checks the format and backs up the file before saving. If the file has changed in the meantime, nothing is overwritten and your draft stays.

- Files marked **Missing** cannot be opened, and Modus does not create them. Files marked **Read-only** can only be read.
- Rules files, Skill folders, separate MCP files, credentials, logs and caches are not listed. If a settings file also holds MCP servers, you see and edit the whole file, including any keys.
- If you see two files called `settings.json` for Qoder, check the path and [client label](./settings.md#tool-management). **IDE** identifies the editor settings. **APP / CLI** marks the single file shared by the desktop app and command line.
- To add another file or change where Modus looks, open the agent in [Settings](./settings.md#tool-management).

## Limits

Modus works this out from files on your Mac. It does not read your conversations, connect to MCP servers or run hooks. A hook that needs a shell to work out its path is listed without being checked. An agent's command line, desktop app and editor extension may differ. For a few agents, the loading rules come from official documentation or files that ship with the app, as marked in the [README](../README.md).
