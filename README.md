<div align="center">

<img src="docs/assets/icon.png" width="96" alt="">

# Modus

**Make every agent work your way**

Manage your rules, Skills, MCP servers, hooks and config files in one place. Works with Claude Code, Codex, Cursor and 18 more tools.

[![version](https://img.shields.io/github/v/release/leon4z/Modus?label=version&color=blue)](https://github.com/leon4z/Modus/releases/latest)
[![GPL-3.0 license](https://img.shields.io/badge/license-GPL--3.0-orange)](https://github.com/leon4z/Modus/blob/main/LICENSE)
![Notarized by Apple](https://img.shields.io/badge/Apple-notarized-brightgreen)
![macOS 13.1+ on Apple silicon](https://img.shields.io/badge/platform-macOS%2013.1%2B%20%7C%20Apple%20silicon-lightgrey)

[**Download for macOS**](https://github.com/leon4z/Modus/releases/latest) · [Website](https://modus.byleon.app/) · [Docs](docs/README.md) · [Changelog](docs/changelog.md) · [简体中文](README.zh-CN.md)

</div>

## Installed doesn't mean every agent has it

Ask an agent to install a Skill and it often lands in that agent's own folder. Switch to another agent and there is no error and no warning. The results are just never quite right. Only when you ask “Why didn't you use that skill?” do you learn that it cannot see it.

## See who can use what

Every Skill card shows which agents can use it.

![Skills and the tools that can use them](docs/assets/skills_en.png)

Pick an agent to see the rules, Skills, MCP servers, hooks and plugins it can use, where each one comes from and why others are not available. Choose a project to include what it adds. Problems such as broken links and missing scripts are listed first, and you can edit rules, MCP servers and config files right there.

![What Claude Code can use](docs/assets/agents_en.png)

## Install a Skill once. Write a rule once.

Install a Skill for every agent you choose in one go. Or keep a single copy in the shared folder and link it to the tools that do not read it. You can also copy a Skill you refined in one tool to another.

Keep one set of rules and sync it to the tools you choose. Review the changes for each tool first. Nothing is written until you confirm. Modus only updates the section it manages and leaves the rest of your file alone.

![Add a rule in Modus and sync it to 21 agents](docs/assets/demo_en.gif)

## Find it, and understand it

Search and install Skills, MCP servers and plugins in Discover, start from the people and organizations behind them, or paste a GitHub link. Read every file before you install it, and translate documents between English and Simplified Chinese. Install an MCP server to several agents at once, and see which agents already have it. Plugins come from the official list of each agent. Look inside, install or uninstall them, and install one in several agents where they support it.

<table>
  <tr>
    <th width="50%">Discover</th>
    <th width="50%">MCP</th>
  </tr>
  <tr>
    <td><img src="docs/assets/discover_en.png" alt="Skills to browse and install"></td>
    <td><img src="docs/assets/mcp_en.png" alt="MCP servers and the agents that have them"></td>
  </tr>
</table>

## Or ask an agent to tidy up

Install the command line tool in Settings, then ask any agent: “Use Modus to check what is wrong with my Skills.” It can find broken links and copies you do not need, and change rules, Skills, MCP servers, plugins, hooks and config files for you. Each change is shown before it is made. The Skill that comes with it tells the agent to ask you before it deletes, uninstalls or installs something from the internet. [How it works](docs/command-line.md)

## You approve every change

- **Review before writing**: Syncing rules, installing or deleting Skills and adding MCP servers list the affected files first and wait for you to confirm.
- **No silent overwrites**: If a file changed elsewhere, Modus stops the save and keeps your draft.
- **A way back**: Modus backs up MCP and config files before saving, and deleted Skills go to the Trash.
- **Stays on your Mac**: There is no account, and your config files are never uploaded. Translation uses macOS by default. Text is sent out only if you switch to an online service or an AI provider.

## Supported tools

![Home in Modus](docs/assets/dashboard_en.png)

| Tool | Rules | Skills | MCP | Configs | Agents page |
| --- | :---: | :---: | :---: | :---: | :---: |
| Antigravity | ✓ | ✓ | ✓ | ✓ | ✓\* |
| Claude Code | ✓ | ✓ | ✓ | ✓ | ✓ |
| CodeBuddy | ✓ | ✓ | ✓ | ✓ | ✓ |
| Codex | ✓ | ✓ | ✓ | ✓ | ✓ |
| DeepSeek Harness (dsh) | ✓ | ✓ | ✓ | ✓ | ✓\* |
| GitHub Copilot | ✓ | ✓ | ✓ | ✓ | ✓ |
| Grok Build (formerly Cursor) | ✓ | ✓ | ✓ | ✓ | ✓ |
| Hermes Agent | ✓ | ✓ | ✓ | ✓ | ✓ |
| Kimi Code | ✓ | ✓ | ✓ | ✓ | ✓ |
| Kiro | ✓ | ✓ | ✓ | ✓ | ✓\* |
| MiniMax Code | ✓ | ✓ | ✓ | ✓ | ✓ |
| OpenClaw | ✓ | ✓ | ✓ | ✓ | ✓ |
| OpenCode | ✓ | ✓ | ✓ | ✓ | ✓ |
| Pi Agent | ✓ | ✓ | ✓ | ✓ | ✓ |
| Qoder | ✓ | ✓ | ✓ | ✓ | ✓\* |
| Qoder CN | ✓ | ✓ | ✓ | ✓ | ✓\* |
| TRAE | ✓ | ✓ | ✓ | ✓ | ✓\* |
| TRAE CN | ✓ | ✓ | ✓ | ✓ | ✓\* |
| WorkBuddy | ✓ | ✓ | ✓ | ✓ | ✓ |
| WorkBuddy AI | ✓ | ✓ | ✓ | ✓ | ✓ |
| ZCode | ✓ | ✓ | ✓ | ✓ | ✓\* |

\* Agents page only. Rules, Skills, MCP and config for these tools have been checked on a Mac. Some details on the Agents page, such as the order in which project rules are found or when hooks run, come from official documentation or files that ship with the app and have not all been confirmed by running the agent.

- **Rules** means the tool can receive your global rules. **MCP** and **Configs** mean you can view and edit existing entries or files. For DeepSeek Harness, this covers the static MCP entries Modus can locate. WorkBuddy and WorkBuddy AI store rules per account, so choose a file in Settings if Modus cannot identify the current one.
- To add another tool, enter its name and config folder in Settings. Windsurf and Devin Desktop are not supported at the moment.

Support is based on each tool's official documentation and testing on macOS.

## Install

1. Download the `.dmg` from [GitHub Releases](https://github.com/leon4z/Modus/releases/latest) and drag Modus to Applications, or install it with Homebrew:

   ```bash
   brew install --cask leon4z/tap/modus
   ```

2. Choose the tools to manage when you first open it. This step does not change any of their files.

Modus requires a Mac with Apple silicon and macOS 13.1 or later. System translation requires macOS 15 or later.

Found a problem or have an idea? [Send feedback](https://github.com/leon4z/Modus/issues/new/choose).

<details>
<summary>Try Modus Preview</summary>

[Modus Preview](https://github.com/leon4z/Modus/releases/tag/modus-test) installs alongside the stable app, with its own settings, backups and updates. Both work with your real tool files, so avoid editing the same file in both at once.

If you used an old pre-release copy, quit it and install `Modus Preview.app` separately. Keep the stable `Modus.app` in place. If the old copy is also named `Modus.app`, confirm which one it is before proceeding.

</details>

## FAQ

**Why can't some agents see a Skill I installed?**<br>
Each agent only reads the folders it knows. When you ask an agent to install a Skill, it often puts it in its own folder, where other agents do not look. `~/.agents/skills` is a folder many tools share, but not every tool reads it. Modus shows who can use each Skill, and can install or link it to the tools you choose.

**Can Modus break my files?**<br>
When you sync rules, Modus only updates the section it manages. It backs up existing rule, MCP and config files before changing them.

**How do I undo a change?**<br>
Backups are in `~/.modus/backups/`. Find the file and copy it back. Deleted Skills stay in the Trash until you empty it.

**When does Modus go online?**<br>
Modus goes online to check for updates and download them. Searching on the Discover page sends your search terms to skills.sh for Skills or to GitHub for MCP servers. Repositories are downloaded from GitHub, plugin lists and plugins from GitHub or the company behind the agent, and installing a plugin lets the agent download it. Modus also does so when a document you preview contains web images, or when you choose online or AI translation. Once a day at most, when you use Modus, it sends its version number to the Modus website, so that we can estimate how many people use it. The count is stored without your IP address or anything that identifies you, and you can turn it off in Settings → About.

**How do I uninstall it?**<br>
If you installed the command line tool, uninstall it in Settings → General first. Then quit Modus and move it to the Trash. Rules and Skills you already synced stay in place and keep working. To remove the rules too, open **Rules → Injection targets** before uninstalling, stop syncing and choose to remove the injected rules. Settings and backups are in `~/.modus/`, which you can delete when you no longer need them.

**Can I switch models or accounts with Modus?**<br>
No. Modus does not proxy model requests or manage model accounts and subscriptions.

## Documentation

- [Public docs](docs/README.md)
- [Home](docs/dashboard.md)
- [Agents](docs/agents.md)
- [Rules](docs/rules.md)
- [Skills](docs/skills.md)
- [Discover](docs/discover.md)
- [MCP](docs/mcp.md)
- [Command line](docs/command-line.md)
- [Settings](docs/settings.md)
- [Changelog](docs/changelog.md)

Want to work on Modus? See [CONTRIBUTING.md](CONTRIBUTING.md).

## Acknowledgements

Thanks to the [LINUX DO](https://linux.do) community for the discussions and support.

## License

[GPL-3.0](https://github.com/leon4z/Modus/blob/main/LICENSE). Versions up to 1.0.22 were released under MIT.

To use Modus code in a closed source product, [contact me](https://github.com/leon4z/Modus/issues/new/choose) for a separate license.
