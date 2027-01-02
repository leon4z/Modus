# 命令行

[English](./command-line.md)

在应用里能做的事，用 `modus` 命令也能在终端里做。你可以自己用，不过它主要是给 Mac 上的 AI 智能体准备的，让它们替你整理。比如让它找出重复的技能，或者给每个智能体配上同样的 MCP。

它是应用的一部分，使用同一份设置，不用另外下载。用的时候也不必打开应用。

## 安装

1. 打开“设置 → **通用**”，点**命令行工具**旁边的**安装**。这会添加 `modus` 命令和一个小技能，技能告诉智能体什么时候用、怎么用这个命令。整个过程不下载任何东西。如果终端不会到命令所在的文件夹里查找，Modus 会提醒你。
2. 对智能体说，比如：“用 Modus 看看我的技能有什么问题。”

在 Modus Preview 里，命令和技能都叫 `modus-preview`。

点**卸载**会把两者一起移除，技能会移到废纸篓。

## 查看现状

```bash
modus status                    # 这台 Mac 上有哪些智能体
modus check                     # 哪些坏了、过期了，或者可以整理
modus agent show claude-code    # 某个智能体加载的全部内容
modus guide                     # 所有命令和示例
```

在任何命令后加 `--help` 可以查看选项，加 `--json` 会输出方便程序读取的结果。

## 修改

会改动内容的命令，第一次运行只列出要改什么，并给出一个确认码。这时什么都还没有改：

```bash
modus mcp add --featured context7 --agent codex
```

把同一条命令加上 `--confirm` 和确认码再运行一次，才会执行。确认码只对这一次改动有效。如果期间文件有变化，Modus 会停下，让你重新看一遍。

智能体可以自己运行第二条命令。随附的技能会要求它在删除、卸载或安装网上的内容之前先问你，但它是否严格照做，取决于智能体本身。

规则、技能、MCP、插件、Hooks 和配置文件都可以这样修改。Modus 会备份它改动的文件，删除的技能会移到废纸篓。

Hermes 的 profile 和 OpenClaw 的 Agent 可以单独指定，例如 `--agent hermes-agent:coder` 或 `--agent openclaw:main`。`modus agent list` 会列出名称。`all` 不会改动它们，已经加入全局规则同步的除外。

## 密钥

命令会留在终端历史和你与智能体的对话里，所以 Modus 不接受直接写在命令中的密钥。请把密钥放进环境变量，在命令里写变量名：

```bash
modus mcp add docs --url https://example.com/mcp --secret 'Authorization=Bearer env:DOCS_KEY' --agent codex
```

Modus 只显示密钥的名称，不显示内容。唯一的例外是 `modus config read --raw`，它会原样显示配置文件。

## 适用范围

命令行需要先装有 Modus 应用，只能在 macOS 上使用，输出为英文。插件来自本机文件夹、而文件夹已经不在时，`modus check` 会指出来，目前支持 Claude Code、Codex、Grok Build、OpenCode 和 Pi，其他智能体不做这项检查。

如果旧版 Modus 或 Modus Preview 正开着，你仍然可以查看内容和预览修改。确认修改前请先退出它，否则它可能会覆盖这次改动。
