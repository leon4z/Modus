# Modus Changelog

[简体中文](./changelog.zh-CN.md)

## 1.0.24 - 2026-12-31

- Secondary text is easier to read. Empty and loading messages, descriptions on the Rules page, and subtitles in the file viewer were too faint. They now match other secondary text.
- Wording is more consistent. Ellipses are written the same way everywhere, the note about global rules is shorter, and a single file reads "1 file".
- Screen readers can tell the language. The page language follows the one you chose in Settings.

## 1.0.23 - 2026-12-31

- Modus is now licensed under GPL-3.0 instead of MIT. You can still use, change and share it for free. If you share a changed version, you must offer its source code under the same license. Versions up to 1.0.22 stay under MIT.
- You can turn off automatic update checks in Settings → **About**. Modus then checks only when you select **Check for Updates**. They are on by default, and now run once a day instead of once an hour.
- The **About** tab is easier to scan. Updates, links, privacy and troubleshooting have their own sections, and each link shows where it leads.
- The switch for the usage count moved to Settings → **About** and is now called **Help Improve Modus**. What is sent has not changed: only the version number. If you had turned it off, it stays off.

## 1.0.22 - 2026-12-30

- New `modus` command, so that your agents can tidy up for you. Select **Install** next to **Command line tool** in Settings → **General**. This adds the command and a small Skill that tells agents how to use it. Then ask an agent, for example, "Use Modus to check what is wrong with my Skills."
- The command shows and changes rules, Skills, MCP servers, plugins, hooks and config files. Each change first shows what it would do and a code, and only happens when the command runs again with that code. If a file changed in between, it stops. It does not accept keys, and shows only their names unless you ask for a config file as it is. See the [guide](./command-line.md).
- `modus check` lists what is broken. It also suggests Skills and MCP servers you can remove because an agent already gets the same from the shared folder or from a plugin.
- When a command changes something, an open Modus window shows it and keeps what you have not saved.
- Home and the Agents page now say when a plugin comes from a folder on this Mac that no longer exists and the agent cannot get it back. This works for Claude Code, Codex, Grok Build, OpenCode and Pi Agent.
- The Agents page no longer marks an MCP server as overridden when two clients of one agent each have their own with the same name, such as the app and the IDE of Qoder.

## 1.0.21 - 2026-12-29

- Modus now sends its version number to the Modus website, at most once a day while you use it, so that we can estimate how many people use it. Nothing else is in the message, and the count is stored without IP addresses. To stop it, turn off **Send a usage count** in Settings → **General**.
- If the settings file of Modus is damaged, Modus now keeps a copy in `~/.modus/backups/` and tells you where it is, instead of starting over and writing over your rules.
- The log in Settings → **About** now notes where Modus closed or failed unexpectedly, without the text of the error. It stays on your Mac.

## 1.0.20 - 2026-12-28

- When the command line of an agent is missing, the Plugins tab in Discover now says what it is needed for. For Kiro, Modus can install it with Homebrew after you confirm, and the desktop app uses the plugins too. For Grok Build, it says that these plugins are only for the command line.
- The search in Discover is now at the top right, where the other pages have theirs. It is always open there and stays in view while you scroll.
- Settings has a new **About** tab with the version, updates, what is new and links to the website and GitHub. Logs and performance diagnostics moved there too, so General only has your preferences.
- The Skills and MCP pages now show cards like those in Discover. Each has a letter in its own color, where the item comes from, what it does and the icons of the agents that have it. Text at the bottom left means something needs a look, for example sources with different content.
- An MCP server now opens in a window over the list, with the agents that have it at the top. Close it to return to the same place in the list.

## 1.0.19 - 2026-12-27

- Discover opens with **Publishers**, 45 people and organizations chosen by Modus. Each has a page with a short introduction, links, and their Skills, MCP servers and plugins, which you can view and install there. On the Skills and MCP tabs, select a publisher's name to open the page.
- The Skills in Discover grew from 51 to 199, with new groups for writing, images and video, and product and marketing.
- In Discover, the window with the details now has **Install**, so you no longer have to go back to the list. Descriptions of MCP servers and plugins can be translated there.
- Select a Skill, command, agent or MCP server that a plugin brings to read it in full. Codex plugins that your ChatGPT account already installed now say so.
- Discover now says **Install** and **Uninstall** everywhere, and the MCP page says **Uninstall** too. Reading a plugin and installing it are separate windows, so each has only what you need at that point.
- Plugins of Grok Build, Antigravity, GitHub Copilot, Kiro, ZCode and MiniMax Code are now in Discover, next to Claude Code and Codex. A Claude Code plugin can be installed in Grok Build and ZCode at the same time.
- Uninstall a plugin from the Agents page. Unfold it, or open anything it brings. This also works for CodeBuddy, Qoder, OpenClaw, Hermes Agent, Pi Agent and DeepSeek Harness, whose plugins are not in Discover.
- Uninstall your own MCP servers from the Agents page, without going to the MCP page.
- Plugins you made yourself can be removed from the Agents page too. For Hermes Agent and Antigravity, Modus says that the folder is deleted for good. Those of Grok Build, OpenCode and Pi Agent go to the Trash.
- Delete your own hooks from the Agents page. Modus lists when they run, backs up the file first and changes nothing else in it.
- Installing a Skill, an MCP server or a plugin now takes one window with the same steps: choose where, see what will change, install. Reading about an MCP server has the same large window as the others.
- Discover stays as you left it when you go to another page and come back, including the tab, the search and the place in the list.
- The Agents page now lists the plugins of DeepSeek Harness, and those that current versions of OpenCode install.
- Codex plugins are listed again with recent versions of Codex. Codex now keeps them in your ChatGPT account, so you can read them in Modus and install them in Codex.
- For a complete kit, **How to install** now stays in Modus and gives you a message for your agent, instead of opening GitHub.
- A document with a wide table no longer moves sideways and hides the start of its lines, for example after resizing the window. The table scrolls on its own instead.
- Injecting rules is faster when many agents are enabled. The review opens sooner, and so does writing after you confirm.
- An MCP server is shown as turned off on the Agents page only when its configuration says so. Servers of Antigravity, DeepSeek Harness and Pi Agent were listed as not available and left out of the numbers on Home.
- **Resolve** and **Review** under **Needs attention** now take you to the exact item, which lights up for a moment. Hooks on Home used to open only the top of the agent's page.
- Settings now asks for one thing per agent, its **Config Folder**. Rules, Skills, MCP servers, config files, hooks and plugins all move with it, on every page. Modus checks the folder first, tells you what it found, and keeps the old one if there is nothing in it. This replaces the separate locations for each file.
- If you set separate locations for a built-in agent before, they no longer apply, and the agent uses its default folder again. A global rule file you chose is kept. Your files are not affected.
- Adding an agent now takes a name and its config folder. Modus fills in the rules, Skills, MCP and config files it recognizes, and you can set the rest yourself.
- Whether an agent reads the shared Skills folder is now worked out by Modus instead of a switch in Settings.
- To choose the global rule file of an agent, right-click a file on the Rules page. The same menu now brings back the default. The file you choose is also listed on the Agents page, wherever it is.
- Agents that share a logo, such as Qoder and Qoder CN, now carry a small mark on the icon.
- Logs in Settings are easier to read, with local time and the newest entry first. Exported files are unchanged.
- The MCP page now shows the program that an MCP server of OpenCode runs, instead of the word “local”.
- An MCP server opens with even indentation, and saving keeps the indentation of the file.
- The Global Rules page says so when there are no rules yet. The Skills page no longer shows the number of the selected agent next to the total.

## 1.0.18 - 2026-12-26

- New Agents page. See which rules, Skills, MCP servers, hooks and plugins each built-in agent can use, where they come from, roughly how many tokens they take, and why others are not available. Choose a project to include what it adds, with search and projects grouped by folder.
- On the Agents page, what a plugin brings is listed only with the plugin. Select it to unfold its Skills, MCP servers and hooks.
- The Agents page checks hooks, the commands an agent runs by itself, without running them. It points out missing scripts, scripts without permission to run and repeated commands. The list hides keys and full web addresses.
- New Discover page. Browse a selection of Skills grouped by what they are for, search skills.sh or paste a GitHub link. You can read and translate every file before adding a Skill to the shared folder or to the agents you select. Repositories you have opened are kept on your Mac, so they open at once next time. Modus points out scripts and never replaces a Skill with the same name.
- Discover also has MCP servers and plugins. Add an MCP server to several agents at once, after reviewing what will be written with keys covered. Browse the official plugins of Claude Code and Codex, see what each contains, and add or remove it with the agent's own command.
- The Agents page starts with what needs attention for that agent, with the same number as on Home. Home also reports hooks that cannot work, and no longer marks every agent that uses a Skill with several versions.
- A Skill now names the clients of an agent, such as APP or CLI, only when the agent has separate copies for them. The Manage page also marks folders that only some clients read, for example "CLI only".
- On the Agents page, select any rule, Skill, MCP server or hook to read it, including those from plugins and projects and those that are not available. Skills show all their files.
- Rules, Skills, MCP servers, hooks and plugins on the Agents page now show their state the same way. What works has no label. What does not is folded under **Not available** with a short label for the reason, and only what needs fixing is orange. Point to a label to see what it means. Hooks are named after the app or script behind them and share one row.
- Edit your own rules and MCP servers, and those of a project, without leaving the Agents page. The file is backed up first, and a file that changed in the meantime is not overwritten.
- Config is now part of the Agents page instead of a page of its own. Open an agent and select a file under **Config files** to read, search or edit it. Agents you added yourself are listed there too, with their config files.
- Numbers on Home now count what an agent can use, including what plugins bring, and match the Agents page. Selecting one opens that section. They also fill the whole card.
- The MCP page can remove a server. Only that entry is deleted, and the file is backed up first.
- CodeBuddy's separate MCP file for the command line is now listed when it exists.
- Dashboard is now Home. It lists problems that need attention, such as broken Skill links, copies with different content, global rules that are out of sync and configuration files that cannot be read. Each one opens the page where you can fix it. Below, cards or a table show what each agent has. Choose the view in Settings.
- Skills, rules and MCP servers opened from Home, Agents or Discover now appear over that page. Closing them brings you back to where you were.
- Home no longer reports an agent that is installed but has not been opened yet. It does report a path you set in Settings that does not exist.
- In Settings, an agent with several MCP or config files lists one per line, and editing no longer joins them into one path. Locations that cannot be changed say so. Click anywhere on an agent's row to open or fold it, also while editing.
- When agent names do not fit in one row, the selector now keeps the name of the selected agent and shows the others as icons. Point to an icon to see its name.
- Modus now calls the apps it manages agents instead of tools.
- Keyboard shortcuts follow the new sidebar order. `⌘2` opens Agents, and Rules, Skills and MCP move to `⌘3` through `⌘5`. `⌘6` opens Discover.

## 1.0.17 - 2026-12-24

- Added Kimi Code, MiniMax Code and ZCode. Manage their global rules, Skills, MCP and config files, with separate APP and CLI badges. For ZCode, the command-line version is recognized in its default install location.
- Tool icons are easier to tell apart. DeepSeek Harness now matches the size of the others, Pi has a light outline on the dark theme, and icons with a white background have a soft shadow on the light theme.
- Translating a Skill document now takes one click. Chinese documents become English, and all others become Chinese. The button shows progress, and system translation opens a window only when macOS needs to download languages.
- Adding a Skill to a tool takes fewer clicks. If there is only one way to add it, Add goes straight to the confirmation, which now says whether Modus creates a link or a copy and where it comes from.
- The labels for how a tool uses a Skill now say where it comes from: Reads shared folder, Symlink or Installed separately.
- When two Skills show the same name, the list adds the folder name so you can tell them apart.
- Skill links show the full path they point to, and your home folder is shortened to `~`.
- The tool selector stays inside a small window when many tools are enabled.
- Lists now fade out under the tool selector as you scroll, instead of being cut off in a hard line.
- If you added a custom tool named "Kimi Code", "MiniMax Code" or "ZCode", the built-in tool may replace it, and its custom paths are not kept. Note them down before updating. The tool's own files are not affected.

## 1.0.16 - 2026-12-23

- When you update your global rules, Modus now selects every tool whose copy has not been changed elsewhere. Tools with rules edited outside Modus stay unselected so you can review the difference first. Tools that were already behind before you installed this version also need to be selected once.

## 1.0.15 - 2026-12-23

- Modus now requires macOS 13.1 or later. Earlier installers listed macOS 10.13 by mistake, although the interface relies on features added in macOS 13.1. If your Mac runs an older system, update macOS before installing this version.
- Settings has a Send Feedback button that opens a form on GitHub. Modus does not attach logs or files.
- The window can be made as large as your screen. It was limited to 1440 × 1080.
- The Rules difference list shortens your home folder to `~`.

## 1.0.14 - 2026-12-23

- Releases are now signed with an Apple Developer ID and notarized by Apple, so macOS opens a fresh download without a manual approval.
- Modus tells you about a new version in the bottom right corner. One click downloads, installs and restarts, and Modus never restarts on its own while you have unsaved edits. It checks every hour instead of once a day.
- New look that follows macOS 27, with consistent sidebars, lists, buttons, input fields and light and dark colors. Opening global rules no longer freezes the window.
- Rules show the changes for each tool before you inject them. Files are grouped by tool, with the injection target labeled.
- Skills with the same name share one row that shows which tools can use them, and you can compare their sources. You can create, rename and manage files inside a Skill. Deleted Skills go to the Trash.
- The MCP page has an All view that lists each server with the tools that have it configured.
- Editing an MCP entry leaves comments and formatting elsewhere untouched. Modus refuses to overwrite a file that changed on disk and keeps your draft.
- Modus asks before you lose unsaved edits, whether you switch pages, tools or files, close the window or quit.
- Added an Interface size setting and keyboard shortcuts, and the window reopens where you left it. A More menu shows a file in Finder, opens it in your text editor or copies its path.
- Choosing a translation mode saves it at once. A failed translation explains the reason and offers a retry.
- Added Qoder CN and WorkBuddy AI. Cursor is now listed as Grok Build. Trae Solo and Trae Solo CN are no longer listed separately. Their preferences are kept but inactive.
- Fixed a case where deleting a Skill could remove the only copy when a whole skills folder was a link.
- If you added a custom tool named "Grok", "QoderCN" or "WorkBuddy AI", the matching built-in tool may replace it, and its custom paths are not kept. Note them down before updating. The tool's own files are not affected.

## 1.0.13 - 2026-12-14

- System translation now checks whether the English and Simplified Chinese language packs are ready. If either is missing, you can start the download from Settings. Modus explains why both packs are needed, shows the current step in Chinese or English, and tests translation once the packs are ready.
- Skill previews now translate the top-level YAML `description` along with the document body in all three translation modes. Other fields stay in their original language. The original file is unchanged.
- Previously translated documents with a header get a fresh translation the next time you request one. Cached translations for documents without a header remain available.

## 1.0.12 - 2026-12-13

- Read Skill Markdown in English or Simplified Chinese using system translation on macOS 15 or later, free online services, or your configured AI provider. New users start with system translation. Existing AI settings and opt-outs are preserved.
- Choose from seven free online services. Smart routing adjusts to response times and failures. Priority order follows your list. You can check individual services and control which ones receive text.
- Updated the app icon for Modus and Modus Preview. Preview keeps its blue badge.

## 1.0.11 - 2026-12-13

- Added Antigravity and DeepSeek Harness (dsh) for global rules, Skills, and MCP. Modus can edit existing Antigravity MCP entries. DeepSeek Harness MCP entries are read-only.
- Improved macOS app detection, including separate desktop and CLI badges for Codex when both are installed.
- Paused Windsurf detection and management. Your tool preferences, files, Skill links, and backups are preserved. Devin Desktop is not included.
- Modus and Modus Preview now have distinct names, icons, settings, and update channels. Both can access the same real tool files. Modus Dev uses sample tools and has no updater.

## 1.0.10 - 2026-08-31

- Fixed broken Skill symlink handling so stale links remain visible for safe cleanup without being counted as installed or risking deletion of their targets.
- Rejected invalid or stale Skill uninstall previews and constrained tool-local removal to the selected Skill directory.
- Removed uninstalled tools from active Rules, Dashboard, and Skills state while preserving historical preferences for automatic recovery after reinstall.
- Stopped treating a generic Hermes installer app path as proof that Hermes Agent is installed; current detection uses the verified CLI signal.

## 1.0.9 - 2026-06-11

- Fixed Skill inventory refresh after changing managed tool access so disabled tools disappear from Skills immediately and newly enabled tools refresh again after settings are saved.
- Filtered stale Skill inventory snapshots by the current managed tool scope across Skill lists and detail views.
- Prevented same-name Skills from opening a stale source path that belongs to a disabled tool.

## 1.0.8 - 2026-06-11

- Added cached, read-only Skill Markdown translation backed by configurable OpenAI-compatible or Anthropic Messages-compatible providers.
- Added Markdown translation provider settings with separate API key storage, explicit provider type selection, and connection testing.
- Kept translated Skill views temporary and source-safe while preserving the original file title and path.

## 1.0.7 - 2026-06-08

- Added automatic in-session app update checks so a running app can discover new releases without requiring a restart.

## 1.0.6 - 2026-06-08

- Fixed system appearance mode so the app keeps following macOS automatic light and dark changes while it remains open.

## 1.0.5 - 2026-06-07

- Added separate App and CLI presence evidence for adapted coding tools.
- Showed tool presence as independent APP and CLI badges in Settings instead of a combined state.
- Updated tool research and onboarding notes to record official app/CLI detection evidence before future adapters are integrated.

## 1.0.4 - 2026-06-04

- Updated managed Global Rule block markers to use the Modus product name while preserving compatibility with existing managed blocks.
- Kept legacy managed blocks in sync when their rule content matches, and upgraded them to the new marker names on the next explicit injection.
- Prevented malformed managed block markers from being overwritten or duplicated during sync.

## 1.0.3 - 2026-06-03

- Made the Settings GitHub action open the public Modus project page.

## 1.0.2 - 2026-06-03

- Removed the app icon's outer rim highlight so Finder, Dock, and app preview surfaces show a cleaner icon edge.

## 1.0.1 - 2026-06-03

- Improved CLI tool detection for installed macOS builds by checking common local binary directories when the app is launched without a shell PATH.

## 1.0.0 - 2026-06-03

- Prepared the Modus mainline around the retained local core workflows: Dashboard, Rules, Skills, Config, MCP, and Settings.
- Removed public exposure for advanced workflows that are not part of the current product surface.
- Unified the public product name, README, window title, app chrome, and Settings/About surface around Modus.
- Added Modus app update checks with startup detection, a Settings navigation update tag, explicit install/restart actions, and separate stable/test release manifests.
