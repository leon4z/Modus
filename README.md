<div align="center">

# Modus

**One place to manage how you work with AI**

Rules, Skills, MCP and configs for Claude Code, Codex, Cursor and 15 more tools, all here.

[**Download for macOS**](https://github.com/leon4z/Modus/releases/latest) · [Docs](docs/README.md) · [Changelog](docs/changelog.md) · [简体中文](README.zh-CN.md)

<sub>For Macs with Apple silicon · Notarized by Apple · Free and open source</sub>

</div>

![Modus dashboard](docs/assets/dashboard_en.png)

## Write a rule once, use it everywhere

Keep one set of global rules and sync it to the tools you choose. Review the changes for each tool first. Nothing is written until you confirm. Modus only updates the section it manages and leaves the rest of your file alone.

![Rule changes for each tool](docs/assets/rules_en.png)

## Stop reinstalling the same Skill

Every Skill shows which tools can use it. Link a shared Skill to other tools and maintain a single copy, or copy a Skill you refined in one tool to another. You can also translate Skill documents between English and Simplified Chinese.

![Skills and the tools that can use them](docs/assets/skills_en.png)

## Find every MCP server and config

See which tools have each MCP server configured, or browse tool by tool. When something needs to change, open the entry or config file in Modus instead of hunting through hidden folders.

| MCP | Configs |
| --- | --- |
| ![MCP overview](docs/assets/mcp_en.png) | ![Editing a config file](docs/assets/config_en.png) |

## You approve every change

- **Review before writing**: Syncing rules and installing or deleting Skills list the affected files first and wait for you to confirm.
- **No silent overwrites**: If a file changed elsewhere, Modus stops the save and keeps your draft.
- **A way back**: Modus backs up MCP and config files before saving, and deleted Skills go to the Trash.
- **Stays on your Mac**: There is no account, and your config files are never uploaded. Skill translation uses macOS by default. Text is sent out only if you switch to an online service or an AI provider.

## Supported tools

| Tool | Rules | Skills | MCP | Configs |
| --- | :---: | :---: | :---: | :---: |
| Antigravity | ✓ | ✓ | ✓ | ✓ |
| Claude Code | ✓ | ✓ | ✓ | ✓ |
| CodeBuddy | ✓ | ✓ | ✓ | ✓ |
| Codex | ✓ | ✓ | ✓ | ✓ |
| DeepSeek Harness (dsh) | ✓ | ✓ | ✓ | ✓ |
| GitHub Copilot | ✓ | ✓ | ✓ | ✓ |
| Grok Build (formerly Cursor) | ✓ | ✓ | ✓ | ✓ |
| Hermes Agent | ✓ | ✓ | ✓ | ✓ |
| Kiro | ✓ | ✓ | ✓ | ✓ |
| OpenClaw | ✓ | ✓ | ✓ | ✓ |
| OpenCode | ✓ | ✓ | ✓ | ✓ |
| Pi Agent | ✓ | ✓ | ✓ | ✓ |
| Qoder | ✓ | ✓ | ✓ | ✓ |
| Qoder CN | ✓ | ✓ | ✓ | ✓ |
| TRAE | ✓ | ✓ | ✓ | ✓ |
| TRAE CN | ✓ | ✓ | ✓ | ✓ |
| WorkBuddy | ✓ | ✓ | ✓ | ✓ |
| WorkBuddy AI | ✓ | ✓ | ✓ | ✓ |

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

## What Modus does not do

Modus does not proxy model requests or manage model accounts and subscriptions.

## Development

Requirements:

- Node.js 18 or newer
- Rust toolchain
- Tauri 2 CLI, used through the project scripts

Run the development sandbox:

```bash
npm install
npm run tauri:dev
```

The development sandbox writes Modus app data to `~/.modus-dev/` and uses sandbox tool directories. To test against real local tool state before release, use the pre-release entry:

```bash
npm run tauri:pre-release
```

Common checks:

```bash
npm test
npm run build
npm run verify
```

Build commands:

```bash
npm run tauri build
npm run tauri:build:pre-release -- --config '{"version":"1.0.1-test.1"}'
```

## Documentation

- [Public docs](docs/README.md)
- [Dashboard](docs/dashboard.md)
- [Rules](docs/rules.md)
- [Skills](docs/skills.md)
- [Config](docs/config.md)
- [MCP](docs/mcp.md)
- [Settings](docs/settings.md)
- [Changelog](docs/changelog.md)

## License

MIT
