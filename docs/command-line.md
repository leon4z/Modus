# Command Line

`modus` does in a terminal what you do in the app. You can use it yourself, but it is mainly there so that an AI agent on your Mac can tidy up for you. For example, ask it to find Skills you have twice, or to give every agent the same MCP servers.

It is part of the app and uses the same settings, so there is nothing else to install. The app does not have to be open.

## Turn It On

1. Open Settings → **General** and turn on **Command line tool**. Modus shows where it added the command. If your terminal does not look in that folder, Modus says so.
2. Select **Teach agents** to add a small `modus` Skill, so that your agents know when and how to use it.
3. Ask an agent, for example: "Use Modus to check what is wrong with my Skills."

In Modus Preview the command and the Skill are named `modus-preview`.

Turn the setting off to remove the command. Remove the Skill on the Skills page.

## See What You Have

```bash
modus status                    # agents on this Mac
modus check                     # what is broken or out of date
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

## Keys

Commands are recorded in your terminal history and in the conversation with an agent. That is why Modus does not accept keys in a command. Put the key into an environment variable and name the variable:

```bash
modus mcp add docs --url https://example.com/mcp --secret 'Authorization=Bearer env:DOCS_KEY' --agent codex
```

Modus shows the names of keys, not their values. The exception is `modus config read --raw`, which shows a config file exactly as it is.

## Scope

The command line needs the Modus app and runs on macOS only. Its output is in English. If an older version of Modus is still open after an update, close and reopen it before you change something with a command.
