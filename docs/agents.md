# Agents

See which rules, Skills, MCP servers and plugins an agent can use, and why others are not available. This page supports Claude Code and Codex, and it never changes a file.

## Choose a project

Without a project, the page shows what works everywhere. Choose a project to add its own rules, Skills and MCP servers, along with anything from the folders above it. The menu starts with projects you opened here recently, then groups the rest by folder. Search by name or path, or use **Choose Folder…** for any other folder.

## Read the results

- **Labels** show where each item comes from: Personal, Shared, Project, Parent folder, Plugin or Built-in.
- **Plugins** lists each plugin, what it adds and whether it is on. Select one to see only its Skills and MCP servers.
- **Manual only** means the agent will not choose the Skill on its own, but you can call it by name. **On demand** means the content loads when a matching file is used.
- **Not available** lists items with a known reason, such as a broken symlink, a server waiting for approval, or a Skill in a folder the agent does not read.
- **Unconfirmed** covers items Modus cannot check from this Mac, such as Skills and MCP connections in your account. Plugins from your ChatGPT account need you to be signed in to Codex.

Token counts are rough estimates for comparing sizes. For Claude Code, they do not include its built-in Skills.

Your own Skills, rules and MCP servers open in the matching page. Items from a project or plugin can be shown in Finder or opened in your text editor.

## Limits

Modus works this out from files on your Mac. It does not read your conversations or connect to MCP servers. Results follow the command-line versions, so desktop apps and editor extensions may differ.
