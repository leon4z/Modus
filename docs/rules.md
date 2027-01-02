# Rules

[简体中文](./rules.zh-CN.md)

Rules helps the user manage local instruction content for supported AI coding tools.

The module separates two ideas that are easy to mix up:

- Modus global rules: one app-owned rule set that can be written into supported tool files.
- Tool rules: the rule files that already belong to a specific external tool.

This lets the user keep one shared instruction baseline while still inspecting and editing tool-native rule files when they exist.

## Product Functions

- Maintains a Modus-owned global rule.
- Shows which tools can receive the global rule.
- Previews global rule injection before changing tool-owned files.
- Writes only the managed rule section in supported target files.
- Shows each supported tool's own rule files when they are available.
- Lets the user view, search, edit, copy, create, rename, or delete eligible tool rule files.
- Compares rule content when the user needs to inspect differences.
- Tracks whether managed rule sections are synchronized, pending, drifted, or unavailable.
- Lets you stop syncing to a tool and choose whether to keep the injected rules.

## Typical Workflow

1. Open Rules and review the global rule.
2. Edit the global rule content when the shared instruction should change.
3. Save the rule. Modus compares it with the managed section in each target file. Matching files stay in sync even if you copied the rule into Modus from another app or installation.
4. Select **View details** to see the first difference. Red lines show removals and green lines show additions. Expand other tools to review their changes. Missing and unreadable files are listed separately.
5. Select **Inject** to check the targets again. Files that still hold an earlier version saved in Modus are selected for you. A file whose managed section was edited elsewhere stays unselected until you review it. Check the changes and exceptions before confirming.
6. Open a tool's own rule files when tool-specific content needs to be inspected or edited.

## Choose a file for global rules

Open **Rules → Agents** to browse each tool’s files and folders. The **Injection target** label marks the file Modus will update. Each tool has one file list for the current version, with no client or version selector. When clients use different files, the tree shows [client labels](./settings.md#tool-management) alongside the file names. A shared file appears once.

Modus uses a verified default file when available. To choose another file, right-click an eligible file and choose **Set as Global Rule file**. To go back, right-click that file and choose **Use the default Global Rule file**. This saves the path for the next injection. It leaves the file and the tool’s own settings unchanged.

When a tool specifies a global filename, Modus follows it. For verified user rule directories that allow custom names, Modus uses `AGENTS` with the native extension. Kiro uses `~/.kiro/steering/AGENTS.md`. TRAE and TRAE CN desktop use `~/.trae/user_rules/AGENTS.md` and `~/.trae-cn/user_rules/AGENTS.md` respectively. You can still name other rules yourself.

Grok Build defaults to `~/.cursor/rules/AGENTS.mdc`. If the previous `modus.mdc` still contains a managed section or cannot be checked, review it before injecting to avoid duplicate rules. Modus leaves that file in place. On the first injection into a new or empty file, Modus adds `alwaysApply: true` above the managed section. If the file already contains your own rules, review it and select it in the preview to append the managed section. Later injections keep the existing file header. Desktop projects outside your home folder may miss this rule. The standalone TUI uses it with Cursor rule compatibility enabled.

The file tree uses filenames and groups files from different locations by folder. Select a file to see its full path. In WorkBuddy and WorkBuddy AI, the current account and the device have separate groups. Other accounts keep their own files. When you refresh after switching accounts, the file viewer follows the default target if it was open. A different selected file or an unsaved draft stays open.

WorkBuddy and WorkBuddy AI use the current personal or enterprise account’s `SOUL.md` under `~/.workbuddy` and `~/.workbuddy-ai` respectively. After a confirmed sign-out each uses its own device-level `SOUL.md`. If Modus cannot identify the account, refresh or choose a file in Settings. A file chosen in Settings stays fixed across account changes until you reset it. Switching accounts leaves previously injected content in place. If you change accounts during a preview, refresh and review the new path before injecting.

**In sync** means the managed section matches the saved global rules. Check the tool itself to see which rules a particular session uses.

## Members of Hermes Agent and OpenClaw

Each Hermes profile and each OpenClaw agent has its own rule file. Under **Rules → Agents**, their files are grouped by member.

The global rule goes only to the default member. To use it for another one, open **Injection targets**, unfold the members below the agent, select **Join sync** and then inject. New members are never added for you.

- An OpenClaw member needs an `AGENTS.md` first. Modus does not create one in its workspace.
- Cloning a Hermes profile copies the global rule in it too. A member that has not joined keeps that copy without updates. Let it join, or select **Remove rules**.

## File Safety

Rules is file-backed. When Modus writes to external tool files, it should make the change explicit before the write happens.

- In **Injection targets**, select **Stop syncing** to skip a tool in future injections. The default choice keeps the injected rules, so the tool can still read them. If removal is available, select it to preview the impact before confirming. **Join sync** restores the link without writing to the file.
- Review the file paths and affected tools before injection. Explicitly select changes that affect shared files or overwrite a modified section.
- Shared targets are written once. Other managed links prevent removing the shared block. A tool may still read updates that other tools sync to the same file.
- If an external edit invalidates your draft, compare it with the disk copy before retrying. You can keep the draft and use the new disk version as the basis for the next save.
- Deletion moves the original into the Modus backup folder under `rules/<tool ID>/deleted-*/`. It stops if the entry cannot be moved safely.
- The managed section is separated from the rest of the target file.
- Existing content outside the managed section is not treated as Modus-owned content.
- Unsupported, unknown, unreadable, or unconfigured targets are not silently written.
- Tool-native file edits stay scoped to the selected file.

## Unsupported States

Some AI coding tools keep global instructions inside private app settings or do not expose a stable local file for Modus to manage. In those cases, Rules shows the source as unavailable or unsupported instead of guessing a path.

## Scope

Rules manages file-backed local rule sources only. It does not manage project rules, private app-internal rule settings, cloud rules, or rule models that require editing inside another application.
