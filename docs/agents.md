# Agents

See which rules, Skills, MCP servers, hooks and plugins an agent can use, and why others are not available. This page covers every built-in agent.

## Choose a project

Without a project, the page shows what works everywhere. Choose a project to add its own rules, Skills and MCP servers, along with anything from the folders above it. The menu starts with projects you opened here recently, then groups the rest by folder. Search by name or path, or use **Choose Folder…** for any other folder.

## Read the results

**Needs attention** comes first when something is wrong with this agent, with the same number and buttons as on [Home](./dashboard.md). It covers what works everywhere, not the chosen project. A Skill marked **Other versions** has copies with different content elsewhere. Select the label to compare them.

- **Labels** show where each item comes from: Personal, Shared, Project, Parent folder, Plugin or Built-in.
- **Hooks** lists the commands an agent runs by itself, and when. Modus never runs them. It points out scripts that are missing or cannot run, and commands that repeat. The list hides keys and full web addresses. Select a hook to read it exactly as saved.
- **Plugins** lists each plugin, what it adds and whether it is on. Select one to unfold its Skills, MCP servers and hooks. They count in the totals of the other sections but are listed only here. Plugins that are off come last. You can read what they contain, but it does not count. A section is left out when an agent has no such feature.
- **Manual only** means the agent will not choose the Skill on its own, but you can call it by name. **On demand** means the content loads when a matching file is used.
- **Asks first** marks project content the agent may ask you to trust or approve. Modus cannot always see your answer.
- **Not available** lists items with a known reason, such as a broken symlink, a server waiting for approval, or a Skill in a folder the agent does not read.
- **Unconfirmed** covers items Modus cannot check from this Mac, such as Skills and MCP connections in your account. Plugins from your ChatGPT account need you to be signed in to Codex.

Token counts are rough estimates for comparing sizes. For Claude Code, they do not include its built-in Skills.

Select a rule, Skill, MCP server or hook to read it over this page. Closing it brings you back to the same place. This also works for items that are not available, except broken symlinks. MCP servers and hooks show their settings exactly as saved, including keys, so take care when sharing your screen.

## Edit a rule or MCP server

Choose **Edit** to change your own rules and MCP servers, or those of a project and the folders above it. You stay on this page. Modus backs up the file first, and for an MCP server it changes only that entry. If the file has changed in the meantime, nothing is overwritten and your draft stays.

Without an **Edit** button, the content is for reading only. This applies to plugins, built-in content, hooks, Skills of a project, and files a project links or imports from outside its folder. Use the menu at the top to show the file in Finder or open it in your text editor. For your own files, the menu also leads to the Rules or MCP page.

## Limits

Modus works this out from files on your Mac. It does not read your conversations, connect to MCP servers or run hooks. A hook that needs a shell to work out its path is listed without being checked. An agent's command line, desktop app and editor extension may differ. For a few agents, the loading rules come from official documentation or files that ship with the app, as marked in the [README](../README.md).
