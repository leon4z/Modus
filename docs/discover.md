# Discover

Discover helps you find new Skills, MCP servers and plugins, and check them before you add them. Each has its own tab, and a fourth shows who publishes them.

## Publishers

People and organizations chosen by Modus. Find them by name, or show only people or only organizations.

Select one to see a short introduction, links to their website and GitHub, and their Skills, MCP servers and plugins. View and add them as on the other tabs. A page shows up to six Skills. **All Skills in the repository** opens the rest.

- Plugins often include Skills or MCP servers from the same page. For the same agent, choose one or the other.
- **Complete kits** only work as a whole and have their own installer. Modus links to the author's instructions and does not install them.

On the Skills and MCP tabs, select the name of a publisher on a card to open their page.

The list is not a security review, and does not mean that a publisher works with Modus.

## Skills

### Find a Skill

- **Browse** a list of Skills chosen by Modus and grouped by what they are for, such as documents, design or deployment.
- **Search** by name or topic. Results come from [skills.sh](https://skills.sh) and show how often each Skill has been installed.
- **Paste a link** to a GitHub repository, a folder in it, or a page on skills.sh. `owner/repository` works too. Only public repositories can be opened.

### Check it first

Select a Skill to read all of its files. Viewing never adds anything. You can translate documents, or open the original on GitHub. Images in a document are shown as text, so their hosts are not contacted.

Modus points out:

- Scripts and programs that an agent may run.
- Commands in `SKILL.md` that run as soon as an agent loads the Skill.
- Links that will not be added.
- Skills on your Mac with the same name, and whether their content is the same. Choose **Compare** to see the differences.

These notes are facts about the files, not a safety rating. Read a Skill from an author you do not know before you add it.

### Add it

Choose **Add** in the list or while reading a Skill, then where to put it:

- **Shared folder** puts one copy in `~/.agents/skills/` for every agent that reads it. For other agents, link it afterwards on the [Skills](./skills.md) page.
- **Selected agents** puts a separate copy in the folder of each agent you select.

Modus adds the version you just viewed once GitHub confirms it is current. If there is a newer one, the window says so and lets you view it first. The same notes about scripts and matching names appear before you confirm. It never replaces a Skill with the same name. To use a newer version, delete the old one on the Skills page and add it again.

## MCP servers

**Browse** servers chosen by Modus, or **search** the MCP directory of GitHub. Servers marked "Set up by hand" need more than an address or one command, so Modus only shows them and links to their website.

Select a server to read about it. If its description is in another language, you can translate it. Choose **Add** there or in the list, then:

1. Select the agents. An agent is unavailable if it already has a server with that name, cannot use this kind of server, or has a file Modus cannot read.
2. Check the name and enter any keys. You can leave keys empty and fill them in later on the [MCP](./mcp.md) page.
3. Review what will be written to each file. Keys are covered.
4. Add. If one agent fails, the others are kept and you can try that one again.

Modus writes keys as plain text into the agent's own configuration file, because that is where the agent reads them. Existing files are backed up first. Servers that run on your Mac need Node.js or uv, and Modus tells you if they are missing. Some servers ask you to sign in the next time you use them in the agent.

## Plugins

Plugins are available for Claude Code and Codex. The lists come from their makers.

Select a plugin to read about it and add it, all in one window. It shows the Skills, commands, agents and MCP servers the plugin brings, says whether it has hooks, and shows the exact command Modus will run. Select a Skill, command, agent or server to read it in full. Hooks run commands by themselves, so check the source of a plugin that has them. Adding and removing is done by the agent's own command line, which has to be installed. If the command fails, Modus shows its answer.

Codex plugins marked **Installed by your ChatGPT account** are already in Codex. To remove one, use ChatGPT or Codex. Removing a Claude Code plugin keeps the data it saved.

## Privacy

Skill searches are sent to skills.sh, and MCP searches to GitHub. Opening a repository downloads it from GitHub. Opening the Plugins tab or the page of a publisher may download the Claude Code list from GitHub, and adding a plugin lets the agent download it. Links you paste are not sent to skills.sh or the MCP directory. Keys you enter are written only to the files you confirm. No account is needed.

Modus keeps downloaded repositories on your Mac, up to 200 MB, so they open at once next time. It then asks GitHub whether there is a newer version.
