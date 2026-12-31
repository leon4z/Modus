# Discover

[简体中文](./discover.zh-CN.md)

Discover helps you find new Skills, MCP servers and plugins, and check them before you install them. Each has its own tab, and a fourth shows who publishes them. When you go to another page and come back, Discover is as you left it.

## Publishers

People and organizations chosen by Modus. Find them by name, or show only people or only organizations.

Select one to see a short introduction, links to their website and GitHub, and their Skills, MCP servers and plugins. View and install them as on the other tabs. A page shows up to six Skills. **All Skills in the repository** opens the rest.

- Plugins often include Skills or MCP servers from the same page. For the same agent, choose one or the other.
- **Complete kits** only work as a whole and have their own installer, so Modus does not install them. **How to install** gives you a message to send to your agent, commands to copy where the author has them, and a link to the author's instructions.

On the Skills and MCP tabs, select the name of a publisher on a card to open their page.

The list is not a security review, and does not mean that a publisher works with Modus.

## Skills

### Find a Skill

- **Browse** a list of Skills chosen by Modus and grouped by what they are for, such as documents, design or deployment.
- **Search** by name or topic. Results come from [skills.sh](https://skills.sh) and show how often each Skill has been installed.
- **Paste a link** to a GitHub repository, a folder in it, or a page on skills.sh. `owner/repository` works too. Only public repositories can be opened.

### Check it first

Select a Skill to read all of its files. Viewing never installs anything. You can translate documents, or open the original on GitHub. Images in a document are shown as text, so their hosts are not contacted.

Modus points out:

- Scripts and programs that an agent may run.
- Commands in `SKILL.md` that run as soon as an agent loads the Skill.
- Links that will not be installed.
- Skills on your Mac with the same name, and whether their content is the same. Choose **Compare** to see the differences.

These notes are facts about the files, not a safety rating. Read a Skill from an author you do not know before you install it.

### Install it

Choose **Install** in the list or while reading a Skill, then where to put it:

- **Shared folder** puts one copy in `~/.agents/skills/` for every agent that reads it. For other agents, link it afterwards on the [Skills](./skills.md) page.
- **Selected agents** puts a separate copy in the folder of each agent you select.

The window lists the folders it will create.

Modus installs the version you just viewed once GitHub confirms it is current. If there is a newer one, the window says so and lets you view it first. The same notes about scripts and matching names appear before you confirm. It never replaces a Skill with the same name. To use a newer version, delete the old one on the Skills page and install it again.

## MCP servers

**Browse** servers chosen by Modus, or **search** the MCP directory of GitHub. Servers marked "Set up by hand" need more than an address or one command, so Modus only shows them and links to their website.

Select a server to read about it. If its description is in another language, you can translate it. Choose **Install** there or in the list, then:

1. Select the agents. An agent is unavailable if it already has a server with that name, cannot use this kind of server, or has a file Modus cannot read.
2. Check the name and enter any keys. You can leave keys empty and fill them in later on the [MCP](./mcp.md) page.
3. Review what will be written to each file, shown below in the same window. It follows your changes, and keys are covered.
4. Install. If one agent fails, the others are kept and you can try that one again.

Modus writes keys as plain text into the agent's own configuration file, because that is where the agent reads them. Existing files are backed up first. Servers that run on your Mac need Node.js or uv, and Modus tells you if they are missing. Some servers ask you to sign in the next time you use them in the agent.

## Plugins

Each agent has its own list, from the company behind it. Modus shows the agents you have turned on: Claude Code, Codex, Grok Build, Antigravity, GitHub Copilot, Kiro, ZCode and MiniMax Code. If you use none of them, it shows Claude Code and Codex.

Select a plugin to read about it. You see the Skills, commands, agents, MCP servers and instructions it brings, and whether it has hooks. Select any of them to read it in full. MiniMax Code does not publish what its plugins contain.

Choose **Install** there or in the list, then:

1. Select the agents. Plugins of Claude Code can also go to Grok Build and ZCode, where some of their features may not work.
2. Check what the plugin contains and the exact commands Modus will run. Hooks run commands by themselves, and installing a plugin that has them means you agree to that.
3. Install. If one agent fails, Modus shows its answer and you can try that one again.

The agent's own command line does the work, so it has to be installed. To use the plugin in all projects, start a new session.

If the command line is missing, you can still browse:

- **Kiro**: Its desktop app and command line share their plugins. **Install command line** shows the Homebrew command and runs it after you confirm. Without Homebrew, Modus opens the instructions of Kiro. If a password is needed, the installation stops and you can run the command in a terminal.
- **Grok Build**: These plugins are only for the command line, `grok`. The desktop app does not use them, so Modus does not offer to install it.

**Uninstall** is in the same places, and on the [Agents](./agents.md) page. Plugins of MiniMax Code can only be uninstalled here, and those of Grok Build, Antigravity and Kiro only on the Agents page. Claude Code and Grok Build keep the data a plugin saved.

Recent versions of Codex install plugins into your ChatGPT account. Modus shows a selection published by OpenAI for you to read, and you install them in Codex. Those marked **Installed by your ChatGPT account** are already there.

## Privacy

Skill searches are sent to skills.sh, and MCP searches to GitHub. Opening a repository downloads it from GitHub. Opening the Plugins tab or the page of a publisher may download the lists of Claude Code and Codex from GitHub. The other lists and plugins are downloaded from GitHub or from the company behind the agent when you open them. Installing a plugin lets the agent download it, and installing a command line lets Homebrew do so. Links you paste are not sent to skills.sh or the MCP directory. Keys you enter are written only to the files you confirm. No account is needed.

Modus keeps downloaded repositories on your Mac, up to 200 MB, so they open at once next time. It then asks GitHub whether there is a newer version.
