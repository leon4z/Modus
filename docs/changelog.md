# Modus Changelog

- Status: active
- Source-of-Truth: false
- Type: note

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
