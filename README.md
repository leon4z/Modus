<div align="center">

<img src="docs/assets/icon.png" width="96" alt="">

# Modus

**Make every agent work your way**

Manage your rules, Skills and MCP in one place, across Claude Code, Codex, Cursor and 18 more tools.

[![version](https://img.shields.io/github/v/release/leon4z/Modus?label=version&color=blue)](https://github.com/leon4z/Modus/releases/latest)
[![MIT license](https://img.shields.io/badge/license-MIT-orange)](https://github.com/leon4z/Modus/blob/main/LICENSE)
![Notarized by Apple](https://img.shields.io/badge/Apple-notarized-brightgreen)
![macOS 13.1+ on Apple silicon](https://img.shields.io/badge/platform-macOS%2013.1%2B%20%7C%20Apple%20silicon-lightgrey)

[**Download for macOS**](https://github.com/leon4z/Modus/releases/latest) · [Website](https://modus.byleon.app/) · [Docs](docs/README.md) · [Changelog](docs/changelog.md) · [简体中文](README.zh-CN.md)

</div>

![Add a rule in Modus and sync it to 18 agents](docs/assets/demo_en.gif)

## Write a rule once, use it everywhere

Keep one set of global rules and sync it to the tools you choose. Review the changes for each tool first. Nothing is written until you confirm. Modus only updates the section it manages and leaves the rest of your file alone.

![Rule changes for each tool](docs/assets/rules_en.png)

## Stop reinstalling the same Skill

Every Skill shows which tools can use it. Link a shared Skill to other tools and maintain a single copy, or copy a Skill you refined in one tool to another. You can also translate Skill documents between English and Simplified Chinese.

![Skills and the tools that can use them](docs/assets/skills_en.png)

## See what each agent can really use

Pick an agent to see the rules, Skills, MCP servers, hooks and plugins it can use, where each one comes from and why others are not available. Choose a project to include what it adds. Problems such as broken links and missing scripts are listed first, and you can edit rules, MCP servers and config files right there.

![What Claude Code can use](docs/assets/agents_en.png)

## Find and install Skills, MCP servers and plugins

Search for a Skill or paste a GitHub link, read every file, then install it for the agents you choose. You can also start from 45 people and organizations and see what each has published. Install an MCP server to several agents at once, and see which agents already have it. Browse the official plugins of eight agents, install one in several agents where they support it, and uninstall it again.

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

\* Based on official documentation or files that ship with the app, not yet confirmed by running the agent.

- **Rules** means the tool can receive your global rules. **MCP** and **Configs** mean you can view and edit existing entries or files. For DeepSeek Harness, this covers the static MCP entries Modus can locate. WorkBuddy and WorkBuddy AI store rules per account, so choose a file in Settings if Modus cannot identify the current one.
- You can add other tools by path in Settings. Windsurf and Devin Desktop are not supported at the moment.

Support is based on each tool's official documentation and testing on macOS.

## Install

1. Download the `.dmg` from [GitHub Releases](https://github.com/leon4z/Modus/releases/latest) and drag Modus to Applications.
2. Choose the tools to manage when you first open it. This step does not change any of their files.

Modus requires a Mac with Apple silicon and macOS 13.1 or later. System translation requires macOS 15 or later.

Found a problem or have an idea? [Send feedback](https://github.com/leon4z/Modus/issues/new/choose).

<details>
<summary>Try Modus Preview</summary>

[Modus Preview](https://github.com/leon4z/Modus/releases/tag/modus-test) installs alongside the stable app, with its own settings, backups and updates. Both work with your real tool files, so avoid editing the same file in both at once.

If you used an old pre-release copy, quit it and install `Modus Preview.app` separately. Keep the stable `Modus.app` in place. If the old copy is also named `Modus.app`, confirm which one it is before proceeding.

</details>

## FAQ

**Can Modus break my files?**<br>
When you sync rules, Modus only updates the section it manages. It backs up existing rule, MCP and config files before changing them.

**How do I undo a change?**<br>
Backups are in `~/.modus/backups/`. Find the file and copy it back. Deleted Skills stay in the Trash until you empty it.

**When does Modus go online?**<br>
Modus goes online to check for updates and download them. Searching on the Discover page sends your search terms to skills.sh for Skills or to GitHub for MCP servers. Repositories are downloaded from GitHub, plugin lists and plugins from GitHub or the company behind the agent, and installing a plugin lets the agent download it. Modus also does so when a document you preview contains web images, or when you choose online or AI translation.

**How do I uninstall it?**<br>
Quit Modus and move it to the Trash. Rules and Skills you already synced stay in place and keep working. To remove the rules too, open **Rules → Injection targets** before uninstalling, stop syncing and choose to remove the injected rules. Settings and backups are in `~/.modus/`, which you can delete when you no longer need them.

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
- [Settings](docs/settings.md)
- [Changelog](docs/changelog.md)

Want to work on Modus? See [CONTRIBUTING.md](CONTRIBUTING.md).

## Acknowledgements

Thanks to the [LINUX DO](https://linux.do) community for the discussions and support.

## License

[MIT](https://github.com/leon4z/Modus/blob/main/LICENSE)
