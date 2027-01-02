# Skills

[简体中文](./skills.zh-CN.md)

Skills helps the user inspect and manage local Skill folders used by supported AI coding tools.

Create and manage local Skills in the shared folder or in a supported tool’s own folder.

The shared Skill directory is `~/.agents/skills/`. This is a commonly used user-level Agent Skills directory for Skills that can be reused across compatible local AI coding tools.

Each Skill is a card with its source, its description and the icons of the agents that can use it. Text at the bottom left points out something to check, such as a broken link or sources with different content.

Hover over the icons on a Skill card or focus the card with the keyboard to see source counts, tool usage or installation details. In Manage, the eye opens a source and the folder reveals it in Finder.

## Product Functions

- Shows Skills from the shared Skill directory, `~/.agents/skills/`.
- Shows Skills from supported tool-specific Skill directories.
- Groups multiple local sources for the same logical Skill when they exist.
- Opens the selected source with the tree collapsed for a single file. For writable sources, expand the tree and use the file or folder button in its header. Select a folder to create inside it, or click empty tree space for the root. Press Enter to create or Escape to cancel. New files open for editing.
- Right-click a folder to create items inside it. Right-click a file or folder to reveal it in Finder, rename it, or move it to the macOS Trash. The root `SKILL.md` is protected. Check the path before confirming, especially for folders and shared sources. You can restore items from the Trash.
- Compares two sources by file and highlights text changes.
- Searches and navigates inside visible Skill content.
- Supports editing eligible Skill files.
- Installs a shared Skill into supported tools when the target source allows it.
- Copies a Skill from another tool’s local folder.
- Uninstalls linked Skill sources when the tool source is a link.
- Moves eligible real local Skill folders to the macOS Trash after confirmation.
- Shows abnormal local source states so the user can decide whether to keep, remove, or repair them.

## Views and creation

**All** groups Skills by name and counts distinct sources separately from tools that can use them. **Shared** includes unused Skills and shows direct readers and linked tools. **Agents** shows what the selected tool can access, including broken links that need attention. Use **Add existing skill** to find other Skills you can add.

Choose **New skill** to start a draft. All and Shared default to the shared folder. Agents defaults to the selected tool. If that tool has no writable folder, choose another location explicitly. Enter a lowercase name such as `code-review` and a description. Review the generated `SKILL.md` and the destination before saving. A conflict keeps the draft open and leaves the existing folder intact.

## Typical Workflow

1. Open Skills and choose a managed tool or the shared source view.
2. Select a Skill to inspect its files and content.
3. Choose a target tool and review the available actions.
4. Edit eligible files when local Skill content should change.
5. Check the client label beside each path in **Manage**. Uninstall removes only the selected tool link. Other links and direct access through the shared directory remain available. Review the confirmation preview before uninstalling or deleting.

## Source Types

Skills distinguishes where a Skill came from because the safe action depends on the source.

- Shared source: a Skill stored in `~/.agents/skills/`.
- Tool source: a real Skill folder inside a supported tool's Skill directory.
- Linked source: a tool source that points back to shared content.
- Abnormal source: a missing, broken, duplicated, or inconsistent local source that needs review.

These source labels help the user avoid confusing "remove this tool link" with "delete the real shared Skill folder."

When a tool has Skill directories for different clients, [client labels](./settings.md#tool-management) help you choose the right source. Check the path before editing a Skill that several clients share.

## Using a Skill in another tool

Click **Add** beside the tool in **Manage**. If both ways of adding are available, choose one from the menu.

- **Reads shared folder** means a compatible tool finds the Skill in the shared directory on its own. You do not need to add it.
- **Link Shared Directory** creates a symbolic link in the target tool’s directory. Edits to the shared source are visible through the link.
- **Copy from another tool** creates an independent copy from a recognized tool’s own Skill folder. Shared folders and links to them cannot serve as the copy source.

Use **Copy to shared folder** to keep the original tool folder and create a separate shared copy. You can compare the two at any time. Editing one copy leaves the other unchanged.

## Members of Hermes Agent and OpenClaw

Hermes Agent can have several profiles and OpenClaw several agents, each with Skills of its own. Modus lists them as members of the agent.

- On the Skills page, under **Agents**, choose a member from the menu next to the agents.
- Under **Manage**, each member has its own row. Adding, uninstalling and deleting affect that member only.
- When you install from Discover, choose one or more members. **All members** of OpenClaw is the folder they share.

If OpenClaw is set to let a member use certain Skills only, Modus tells you when you install. It does not change that setting.

## File Safety

Skill operations can affect folders, links, and multiple local sources. Modus should show a confirmation preview for file-changing operations such as install, copy, uninstall, and delete.

The preview explains the action, target paths, and affected sources before the operation is applied.

Deleting a Skill or cleaning up same-name copies moves the whole folder to the macOS Trash. You can restore it from there until you empty the Trash. If macOS cannot move the folder, Modus stops and leaves it in place.

## Scope

Skills manages local files that already belong to the user's shared or tool-specific Skill sources. It does not provide a remote store, global version governance, batch migration, batch update workflow, or automatic cleanup of every abnormal local state.
