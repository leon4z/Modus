# Settings

[简体中文](./settings.zh-CN.md)

Settings controls Modus preferences and local tool management options.

The module is where the user changes how Modus behaves. It keeps app preferences separate from feature actions such as rule injection, Skill installation, configuration saving, or MCP editing.

## Product Functions

- Changes language preference.
- Changes theme preference.
- Turns sending basic usage information on or off in About.
- Installs the [`modus` command](./command-line.md) together with a Skill that tells agents how to use it.
- Checks whether English and Simplified Chinese are ready for offline Markdown translation.
- Enables or disables tools for Modus management.
- Shows detected tools and their local management state.
- Changes the config folder of an agent, or resets it to the default.
- Adds agents Modus does not include.
- Opens local application log views.
- Opens module performance diagnostic views when diagnostics are enabled.
- Exports local logs for troubleshooting.
- Opens the website, the release notes, the GitHub page or a new feedback issue from About.
- Checks for application updates.
- Shows install or restart actions when an application update is available.

## Typical Workflow

1. Open Settings after first launch to choose which tools Modus should manage.
2. Adjust language and theme preferences.
3. Review tool rows when a tool is missing, disabled, or using another config folder.
4. Open logs in **About** only when troubleshooting is needed.
5. Use **About** to check for, install, or complete an available app update.

## System Translation

On macOS 15 or later, expand **Markdown Translation** and select **System (free)**. Modus checks for the English and Simplified Chinese language packs on this Mac. Opening the settings does not start a download.

If either pack is missing, choose **Download language packs** and confirm in the macOS window. macOS downloads the missing languages. Modus then translates a short sample automatically. Once both packs are installed, you can use **Test** to check offline translation.

If you close the system window before the download finishes, Modus checks again when you return to Settings. Choose **Test** after both packs are ready.

## Tool Management

Settings controls Modus' management scope. Disabling a tool removes it from normal Home, Agents, Rules, Skills and MCP surfaces, but it does not delete the external tool's files.

For Antigravity, Qoder and Qoder CN, the **APP**, **IDE** and **CLI** badges identify the clients Modus detected. Qoder CN and WorkBuddy AI have their own settings and files.

In Rules, Skills, MCP and the config files on the Agents page, client labels identify which clients share a file. They appear only when the selected tool has sources for different clients in that view. For example, **APP / CLI** indicates a shared file even if you have only one of those clients installed.

TRAE and TRAE CN share one standalone CLI. With both desktop apps installed, both rows show the CLI badge and TRAE lists the CLI files. With only the Chinese desktop installed, TRAE CN lists those files. With only the CLI installed, a single TRAE CLI row appears.

### Config Folder

Open an agent to see its **Config Folder**. If yours is somewhere else, select the pencil and choose the folder. Rules, Skills, MCP servers, config files, hooks and plugins are then all read from there, and Modus tells you what it found. If it finds nothing, or the folder belongs to another agent, the old folder stays in use.

Grok Build has two folders, `~/.cursor` and `~/.grok`, marked with the clients that use them. Changing a folder only changes where Modus looks. The files stay where they are, and the agent itself is not told about it.

If the folder disappears later, Modus says so on that row and does not go back to the default folder by itself. Use **Reset** to do that.

To add an agent Modus does not include, select **+**, then enter a name and its config folder. Modus fills in the locations it recognizes. Set the others yourself, or leave them empty.

## Logs And Diagnostics

The **About** tab can open local logs from inside the app so the user does not need to browse hidden folders manually. Logs are for troubleshooting and should avoid exposing raw secrets or unnecessary local content.

To report a problem, choose **Send Feedback** in Settings → **About**. It opens a form on GitHub in your browser. Modus does not attach logs or files. If you add an exported log yourself, read it first and remove anything private.

Module performance diagnostics are local and opt-in. They are meant to help diagnose slow module loads or expensive refreshes.

If Modus closes or fails unexpectedly, the log notes the kind of error and where in the code it happened, not the message. This stays on your Mac too.

If the settings file of Modus is damaged, Modus copies it to `~/.modus/backups/` before writing a new one, and shows where the copy is.

## Help Improve Modus

When you open Modus or return to its window, it sends its version number to the Modus website, at most once a day. Nothing else is in the message: no device ID, no list of your agents, no file names. The website keeps only how many times each version was counted per day, without IP addresses.

This is on by default. Turn off **Help Improve Modus** in Settings → **About** to stop it.

## Updates

The **About** tab shows the version and checks for updates. **What's New** opens the release notes. When an update is detected, Modus can show an available update state and guide the user through install or restart actions. The download shows its progress and can be cancelled. If the connection is too slow, it stops and asks you to try again.

Modus checks by itself once a day. Turn off **Check for Updates Automatically** to check only when you select **Check for Updates**.

## Scope

Settings changes Modus-owned preferences and management scope. It does not delete external tool files, rewrite tool-owned sources, or perform module actions that belong to Agents, Rules, Skills, or MCP.
