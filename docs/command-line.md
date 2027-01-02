# Command Line

[简体中文](./command-line.zh-CN.md)

`modus` does in a terminal what you do in the app. You can use it yourself, but it is mainly there so that an AI agent on your Mac can tidy up for you. For example, ask it to find Skills you have twice, or to give every agent the same MCP servers.

It is part of the app and uses the same settings, so there is nothing else to install. The app does not have to be open.

## Install It

1. Open Settings → **General** and select **Install** next to **Command line tool**. This adds the `modus` command, and a small Skill that tells your agents when and how to use it. Nothing is downloaded. If your terminal does not look in the folder of the command, Modus says so.
2. Ask an agent, for example: "Use Modus to check what is wrong with my Skills."

In Modus Preview the command and the Skill are named `modus-preview`.

**Uninstall** removes both. The Skill goes to the Trash.

## See What You Have

```bash
modus status                    # agents on this Mac
modus check                     # what is broken, out of date or could be tidied up
modus agent show claude-code    # everything one agent loads
modus guide                     # all commands, with examples
```

Add `--help` to any command for its options, or `--json` for answers that a program can read.

## Change Something

A command that changes something first shows what it would do, and a code. Nothing has changed at that point:

```bash
modus mcp add --featured context7 --agent codex
```

Run the same command again with `--confirm` and the code to do it. The code only fits that exact change. If a file is different by then, Modus stops and you look again.

An agent can run the second command by itself. The Skill tells it to ask you before it deletes, uninstalls or installs something from the internet, but how strictly it follows that depends on the agent.

You can change rules, Skills, MCP servers, plugins, hooks and config files this way. Modus backs up the files it changes, and Skills you delete go to the Trash.

Name a single Hermes profile or OpenClaw agent with, for example, `--agent hermes-agent:coder` or `--agent openclaw:main`. `modus agent list` shows the names. `all` does not change them, except for those that joined the sync of the global rule.

## Keys

Commands are recorded in your terminal history and in the conversation with an agent. That is why Modus does not accept keys in a command. Put the key into an environment variable and name the variable:

```bash
modus mcp add docs --url https://example.com/mcp --secret 'Authorization=Bearer env:DOCS_KEY' --agent codex
```

Modus shows the names of keys, not their values. The exception is `modus config read --raw`, which shows a config file exactly as it is.

## Scope

The command line needs the Modus app and runs on macOS only. Its output is in English. If a plugin comes from a folder on this Mac that no longer exists, `modus check` reports it for Claude Code, Codex, Grok Build, OpenCode and Pi. Other agents are not checked for this.

If an older version of Modus or Modus Preview is open, you can still look at everything and preview changes. Quit it before you confirm one, because it could overwrite the change.
