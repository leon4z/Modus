<div align="center">

# Modus

**一个地方，管理你的 AI 工作方式**

Claude Code、Codex、Cursor 等 18 个工具的规则、技能、MCP 和配置，都在这里。

[**下载 macOS 版**](https://github.com/leon4z/Modus/releases/latest) · [使用文档](docs/README.md) · [更新日志](docs/changelog.md) · [English](README.md)

<sub>适用于 Apple 芯片的 Mac · 已通过 Apple 公证 · 开源免费</sub>

</div>

![Modus 仪表盘](docs/assets/dashboard_cn.png)

## 规则写一次，多处生效

维护一份全局规则，同步到你选中的工具。写入前可以逐个工具查看差异，确认后才会改动文件。Modus 只更新自己管理的那一段，你原来写在文件里的内容不受影响。

![查看每个工具的规则差异](docs/assets/rules_cn.png)

## 技能不用重复装

每个技能旁边都标出哪些工具能用。共享技能可以链接到其他工具，只需维护一份。某个工具里打磨好的技能，也可以复制给别的工具。英文技能文档可以直接翻译成中文阅读。

![技能列表和可用工具](docs/assets/skills_cn.png)

## MCP 和配置不用到处翻

按服务查看哪些工具配置了它，也可以按工具逐个查看。需要修改时，直接在 Modus 里打开对应的条目或配置文件，不用去找隐藏目录。

| MCP | 配置 |
| --- | --- |
| ![MCP 总览](docs/assets/mcp_cn.png) | ![编辑配置文件](docs/assets/config_cn.png) |

## 改动前，你说了算

- **先看再写**：规则同步、技能安装和删除，都会先列出受影响的文件，由你确认。
- **不覆盖外部修改**：文件在别处被改过时，Modus 会停止保存并保留你的草稿。
- **留有退路**：保存 MCP 和配置前先备份，删除的技能会移到废纸篓。
- **留在本机**：没有账号，也不会上传你的配置文件。技能翻译默认使用系统翻译，只有你改用在线服务或 AI 时，文档内容才会发送出去。

## 支持的工具

| 工具 | 规则 | 技能 | MCP | 配置 |
| --- | :---: | :---: | :---: | :---: |
| Antigravity | ✓ | ✓ | ✓ | ✓ |
| Claude Code | ✓ | ✓ | ✓ | ✓ |
| CodeBuddy | ✓ | ✓ | ✓ | ✓ |
| Codex | ✓ | ✓ | ✓ | ✓ |
| DeepSeek Harness (dsh) | ✓ | ✓ | ✓ | ✓ |
| GitHub Copilot | ✓ | ✓ | ✓ | ✓ |
| Grok Build（原 Cursor） | ✓ | ✓ | ✓ | ✓ |
| Hermes Agent | ✓ | ✓ | ✓ | ✓ |
| Kiro | ✓ | ✓ | ✓ | ✓ |
| OpenClaw | ✓ | ✓ | ✓ | ✓ |
| OpenCode | ✓ | ✓ | ✓ | ✓ |
| Pi Agent | ✓ | ✓ | ✓ | ✓ |
| Qoder | ✓ | ✓ | ✓ | ✓ |
| Qoder CN | ✓ | ✓ | ✓ | ✓ |
| TRAE | ✓ | ✓ | ✓ | ✓ |
| TRAE CN | ✓ | ✓ | ✓ | ✓ |
| WorkBuddy | ✓ | ✓ | ✓ | ✓ |
| WorkBuddy AI | ✓ | ✓ | ✓ | ✓ |

- **规则**指接收全局规则，**MCP** 和**配置**指查看并编辑已有的条目或文件。DeepSeek Harness 只支持 Modus 能定位到的静态 MCP 条目。WorkBuddy 和 WorkBuddy AI 的规则按账户保存，识别不出当前账户时，需要在设置里指定文件。
- 列表以外的工具，可以在设置里按路径添加。Windsurf 和 Devin Desktop 暂不支持。

支持范围依据各工具的官方文档和 macOS 实测整理。

## 安装

1. 从 [GitHub Releases](https://github.com/leon4z/Modus/releases/latest) 下载 `.dmg`，把 Modus 拖进“应用程序”。
2. 首次打开时，选择要管理的工具。这一步不会修改这些工具的文件。

需要 Apple 芯片的 Mac 和 macOS 13.1 或更高版本。系统翻译需要 macOS 15 或更高版本。

遇到问题或有建议，欢迎[提交反馈](https://github.com/leon4z/Modus/issues/new/choose)。

<details>
<summary>试用预览版 Modus Preview</summary>

[Modus Preview](https://github.com/leon4z/Modus/releases/tag/modus-test) 可以与正式版同时安装，设置、备份和更新各自独立。两者都会访问本机真实的工具文件，请避免同时编辑同一个文件。

如果你用过旧的预发布版，请先退出它，再单独安装 `Modus Preview.app`，并保留正式版 `Modus.app`。旧包也叫 `Modus.app` 且无法确定身份时，请先核实再操作。

</details>

## Modus 不做什么

Modus 不代理模型请求，也不管理模型账号和订阅。

## 开发

前提条件：

- Node.js 18 或更新版本
- Rust toolchain
- Tauri 2 CLI，通过项目脚本调用

运行开发沙盒：

```bash
npm install
npm run tauri:dev
```

开发沙盒会把 Modus 应用数据写入 `~/.modus-dev/`，并使用沙盒工具目录。发布前如果需要验证真实本机工具状态，使用预发布入口：

```bash
npm run tauri:pre-release
```

常用检查：

```bash
npm test
npm run build
npm run verify
```

构建命令：

```bash
npm run tauri build
npm run tauri:build:pre-release -- --config '{"version":"1.0.1-test.1"}'
```

## 文档

- [公开文档](docs/README.md)
- [仪表盘](docs/dashboard.md)
- [规则](docs/rules.md)
- [技能](docs/skills.md)
- [配置](docs/config.md)
- [MCP](docs/mcp.md)
- [设置](docs/settings.md)
- [更新日志](docs/changelog.md)

## License

MIT
