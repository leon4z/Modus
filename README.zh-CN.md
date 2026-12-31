<div align="center">

<img src="docs/assets/icon.png" width="96" alt="">

# Modus

**让每个 Agent 都按你的方式工作**

规则、技能、MCP、Hooks、配置文件，一个地方管清楚。支持 Claude Code、Codex、Cursor 等 21 个工具。

[![版本](https://img.shields.io/github/v/release/leon4z/Modus?label=%E7%89%88%E6%9C%AC&color=blue)](https://github.com/leon4z/Modus/releases/latest)
[![GPL-3.0 许可证](https://img.shields.io/badge/%E8%AE%B8%E5%8F%AF%E8%AF%81-GPL--3.0-orange)](https://github.com/leon4z/Modus/blob/main/LICENSE)
![已通过 Apple 公证](https://img.shields.io/badge/Apple-%E5%B7%B2%E5%85%AC%E8%AF%81-brightgreen)
![Apple 芯片，macOS 13.1 或更高版本](https://img.shields.io/badge/%E5%B9%B3%E5%8F%B0-macOS%2013.1%2B%20%7C%20Apple%20%E8%8A%AF%E7%89%87-lightgrey)

[**下载 macOS 版**](https://github.com/leon4z/Modus/releases/latest) · [官网](https://modus.byleon.app/zh/) · [使用文档](docs/README.zh-CN.md) · [更新日志](docs/changelog.zh-CN.md) · [English](README.md)

</div>

## 装好了，不等于都能用

你让一个 Agent 装了技能，它多半只放进自己的文件夹。换到另一个，它不报错，也不提醒，只是产出总差点意思。问它“你怎么没有用那个 skill？”，才知道它根本看不到。

## 谁能用，一眼看清

每个技能的卡片上，都标出哪些 Agent 能用。

![技能列表和可用工具](docs/assets/skills_cn.png)

选一个智能体，就能看到它能用的规则、技能、MCP、hooks 和插件，各自从哪里来，用不了的又是什么原因。选择项目后，项目里的内容也会一起列出。软链接失效、脚本缺失这类问题排在最前面，规则、MCP 和配置文件可以就地修改。

![Claude Code 能用的内容](docs/assets/agents_cn.png)

## 技能装一次，规则写一次

技能可以一次装到你选中的智能体，也可以放进共享目录，只维护一份，再链接给不读取它的工具。某个工具里打磨好的技能，也可以复制给别的工具。

规则只维护一份，同步到你选中的工具。写入前可以逐个工具查看差异，确认后才会改动文件。Modus 只更新自己管理的那一段，你原来写在文件里的内容不受影响。

![在 Modus 里加一条规则，同步到 21 个智能体](docs/assets/demo_cn.gif)

## 找得到，也看得懂

技能、MCP 和插件都能在“发现”里搜索和安装，也可以从个人和组织的主页找起，或者直接粘贴 GitHub 链接。安装前先看每个文件写了什么，英文文档可以直接翻译成中文阅读。MCP 可以一次安装到多个智能体，也能随时查看哪些智能体已经配置了它。插件来自各个智能体的官方列表，可以查看内容、安装和卸载，有的能一次装到多个智能体。

<table>
  <tr>
    <th width="50%">发现</th>
    <th width="50%">MCP</th>
  </tr>
  <tr>
    <td><img src="docs/assets/discover_cn.png" alt="浏览和安装技能"></td>
    <td><img src="docs/assets/mcp_cn.png" alt="每个 MCP 服务和配置了它的智能体"></td>
  </tr>
</table>

## 也可以让 Agent 来整理

在设置里安装命令行工具，然后直接对智能体说：“用 Modus 看看我的技能有什么问题。”它能找出失效的链接和多余的副本，也能替你修改规则、技能、MCP、插件、Hooks 和配置文件。每次修改都会先列出要改什么，再执行。随附的技能会要求它在删除、卸载或安装网上的内容之前先问你。[使用说明](docs/command-line.zh-CN.md)

## 改动前，你说了算

- **先看再写**：规则同步、技能安装和删除、添加 MCP，都会先列出受影响的文件，由你确认。
- **不覆盖外部修改**：文件在别处被改过时，Modus 会停止保存并保留你的草稿。
- **留有退路**：保存 MCP 和配置前先备份，删除的技能会移到废纸篓。
- **留在本机**：没有账号，也不会上传你的配置文件。翻译默认由系统完成，只有你改用在线服务或 AI 时，要翻译的内容才会发送出去。

## 支持的工具

![Modus 首页](docs/assets/dashboard_cn.png)

| 工具 | 规则 | 技能 | MCP | 配置 | 智能体页 |
| --- | :---: | :---: | :---: | :---: | :---: |
| Antigravity | ✓ | ✓ | ✓ | ✓ | ✓\* |
| Claude Code | ✓ | ✓ | ✓ | ✓ | ✓ |
| CodeBuddy | ✓ | ✓ | ✓ | ✓ | ✓ |
| Codex | ✓ | ✓ | ✓ | ✓ | ✓ |
| DeepSeek Harness (dsh) | ✓ | ✓ | ✓ | ✓ | ✓\* |
| GitHub Copilot | ✓ | ✓ | ✓ | ✓ | ✓ |
| Grok Build（原 Cursor） | ✓ | ✓ | ✓ | ✓ | ✓ |
| Hermes Agent | ✓ | ✓ | ✓ | ✓ | ✓ |
| Kimi Code | ✓ | ✓ | ✓ | ✓ | ✓ |
| Kiro | ✓ | ✓ | ✓ | ✓ | ✓\* |
| MiniMax Code | ✓ | ✓ | ✓ | ✓ | ✓ |
| OpenClaw | ✓ | ✓ | ✓ | ✓ | ✓ |
| OpenCode | ✓ | ✓ | ✓ | ✓ | ✓ |
| Pi Agent | ✓ | ✓ | ✓ | ✓ | ✓ |
| Qoder | ✓ | ✓ | ✓ | ✓ | ✓\* |
| Qoder CN | ✓ | ✓ | ✓ | ✓ | ✓\* |
| TRAE | ✓ | ✓ | ✓ | ✓ | ✓\* |
| TRAE CN | ✓ | ✓ | ✓ | ✓ | ✓\* |
| WorkBuddy | ✓ | ✓ | ✓ | ✓ | ✓ |
| WorkBuddy AI | ✓ | ✓ | ✓ | ✓ | ✓ |
| ZCode | ✓ | ✓ | ✓ | ✓ | ✓\* |

\* 仅指智能体页：这些工具的规则、技能、MCP 和配置都已在本机核对，只是智能体页的部分细节，例如项目里的规则按什么顺序查找、Hooks 何时生效，依据的是官方文档或应用自带文件，尚未全部实际运行确认。

- **规则**指接收全局规则，**MCP** 和**配置**指查看并编辑已有的条目或文件。DeepSeek Harness 只支持 Modus 能定位到的静态 MCP 条目。WorkBuddy 和 WorkBuddy AI 的规则按账户保存，识别不出当前账户时，需要在设置里指定文件。
- 列表以外的工具，可以在设置里填写名称和配置目录来添加。Windsurf 和 Devin Desktop 暂不支持。

支持范围依据各工具的官方文档和 macOS 实测整理。

## 安装

1. 从 [GitHub Releases](https://github.com/leon4z/Modus/releases/latest) 下载 `.dmg`，把 Modus 拖进“应用程序”。也可以用 Homebrew 安装：

   ```bash
   brew install --cask leon4z/tap/modus
   ```

2. 首次打开时，选择要管理的工具。这一步不会修改这些工具的文件。

需要 Apple 芯片的 Mac 和 macOS 13.1 或更高版本。系统翻译需要 macOS 15 或更高版本。

遇到问题或有建议，欢迎[提交反馈](https://github.com/leon4z/Modus/issues/new/choose)。

<details>
<summary>试用预览版 Modus Preview</summary>

[Modus Preview](https://github.com/leon4z/Modus/releases/tag/modus-test) 可以与正式版同时安装，设置、备份和更新各自独立。两者都会访问本机真实的工具文件，请避免同时编辑同一个文件。

如果你用过旧的预发布版，请先退出它，再单独安装 `Modus Preview.app`，并保留正式版 `Modus.app`。旧包也叫 `Modus.app` 且无法确定身份时，请先核实再操作。

</details>

## 常见问题

**为什么有的 Agent 看不到我装的技能？**<br>
每个 Agent 只读取自己认识的文件夹。让 Agent 帮你装技能时，它往往只放进自己的文件夹，别的 Agent 就看不到。`~/.agents/skills` 是多个工具共用的文件夹，但不是每个工具都会读取。Modus 会标出每个技能谁能用，也能把它装到或链接到你选中的工具。

**Modus 会改坏我的文件吗？**<br>
同步规则时，Modus 只更新自己管理的那一段。修改已有的规则、MCP 和配置文件前，都会先备份。

**改错了怎么恢复？**<br>
备份在 `~/.modus/backups/`，找到对应文件复制回原处即可。删除的技能在废纸篓里，清空前都能恢复。

**Modus 什么时候会联网？**<br>
检查和下载更新时会联网。在“发现”页搜索时，技能的搜索词会发送给 skills.sh，MCP 的搜索词会发送给 GitHub。仓库从 GitHub 下载，插件列表和插件内容从 GitHub 或智能体的开发公司下载，安装插件时由智能体自己下载。预览的文档里有网络图片，或者你选用在线翻译、AI 翻译时，也会联网。使用 Modus 时，每天最多向官网发送一次版本号，用来估算有多少人在用。计数里不保存 IP，也没有能认出你的信息，可以在“设置 → 关于”里关闭。

**怎么卸载？**<br>
装过命令行工具的，先在“设置 → 通用”里卸载它。然后退出 Modus，移到废纸篓即可。已经同步到各工具的规则和技能会留在原处，继续有效。想一并移除规则，请在卸载前打开“规则 → 注入目标”，停止同步并选择移除已注入的规则。设置和备份在 `~/.modus/`，不再需要时可以自行删除。

**能用 Modus 切换模型或账号吗？**<br>
不能。Modus 不代理模型请求，也不管理模型账号和订阅。

## 文档

- [公开文档](docs/README.zh-CN.md)
- [首页](docs/dashboard.zh-CN.md)
- [智能体](docs/agents.zh-CN.md)
- [规则](docs/rules.zh-CN.md)
- [技能](docs/skills.zh-CN.md)
- [发现](docs/discover.zh-CN.md)
- [MCP](docs/mcp.zh-CN.md)
- [命令行](docs/command-line.zh-CN.md)
- [设置](docs/settings.zh-CN.md)
- [更新日志](docs/changelog.zh-CN.md)

想参与开发，请看[开发说明](CONTRIBUTING.md)（英文）。

## 致谢

感谢 [LINUX DO](https://linux.do) 社区的交流与支持。

## 许可证

[GPL-3.0](https://github.com/leon4z/Modus/blob/main/LICENSE)。1.0.22 及更早的版本以 MIT 发布。

想把 Modus 的代码用在闭源产品里，请先[联系我](https://github.com/leon4z/Modus/issues/new/choose)取得单独授权。
