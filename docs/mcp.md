# MCP

[简体中文](./mcp.zh-CN.md)

MCP helps the user inspect, edit and remove local MCP configuration entries for supported AI coding tools.

The module is focused on configuration text. It shows what Modus can read from local MCP configuration files and lets the user edit supported entries without taking over server lifecycle management.

## Product Functions

- Shows user-level or global MCP configuration sources for supported tools.
- Lists MCP server entries that can be parsed from those sources.
- Shows on each card whether a server is online or runs on this Mac, its host or program, and the agents that have it.
- Opens a single MCP entry's configuration fragment in a window over the list, with its file path. Switch between the agents that have it at the top.
- Supports search inside the opened fragment.
- Saves writable MCP fragments with validation and backup while preserving unrelated configuration.
- Removes an entry after confirmation, with a backup of the file.
- Refreshes MCP sources and entries after local changes.
- Shows unsupported, unreadable, malformed, or empty states without inventing a server status.

## Typical Workflow

1. Open MCP and choose a managed tool.
2. Review the MCP entries Modus found for that tool.
3. Open one entry to inspect the exact configuration fragment.
4. Edit the fragment when the source is writable.
5. Save after validation, then restart or reload the external tool manually if that tool requires it.

## What Modus Shows

MCP entries are parsed from local configuration files. When clients use different files, look for the [client label](./settings.md#tool-management) with the source. Servers with the same name in different files or sections have separate entries. The card then names the source. Modus may show names, transport types, and other non-secret summary information.

The detailed editor shows the selected configuration fragment so the user can inspect or change the text. Values that already exist in the user's local configuration can be visible in the editor because the user opened that file-backed fragment intentionally.

## Add or Remove a Server

Install new servers from [Discover](./discover.md#mcp-servers). To uninstall one, open its entry here or on the [Agents](./agents.md) page and choose **Uninstall**. Modus deletes only that entry and shows where the backup is. Programs, accounts and sign-ins of the server are not touched.

Each Hermes profile has its own servers. In the **Agents** view, choose the profile from the menu next to the agents. When you install from Discover, choose one or more profiles. All OpenClaw agents share one set of servers.

## File Safety

When a save is supported, Modus edits the selected MCP fragment and preserves unrelated configuration in the same file. The save path uses validation and backup before write.

If the source is read-only, missing, malformed, unsupported, or not confirmed, Modus should show the state and avoid offering a normal edit/save flow.

## Scope

MCP manages configuration text only. It does not start or stop MCP servers, test connections, install or uninstall the programs of servers, configure cloud services, or promise that a saved configuration has already taken effect in the external tool.
