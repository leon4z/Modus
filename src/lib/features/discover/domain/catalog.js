// Purpose: Skills chosen by Modus, by what they are for. They come with the app, so the page needs no
// download to show them. `scripts/check-discover-catalog.js` checks that they still exist.
import { githubUrl, skillUrl } from "./discover.js";

export const CATEGORIES = ["documents", "writing", "media", "design", "development", "quality", "deploy", "data", "workflow", "business"];

/**
 * `folder` is set when the repository has other skills with the same name.
 * @typedef {{ repo: string, skill: string, category: string, zh: string, en: string, folder: string }} CatalogSkill
 */

/** @param {string} category @param {string} repo @param {[string, string, string][]} skills @param {string} [parent] @returns {CatalogSkill[]} */
const from = (category, repo, skills, parent = "") => skills.map(([skill, zh, en]) => ({ repo, skill, category, zh, en, folder: parent && `${parent}/${skill}` }));

/** @type {CatalogSkill[]} */
export const CATALOG = [
  ...from("documents", "anthropics/skills", [
    ["pdf", "读取、合并、拆分 PDF，填写表单", "Read, merge and split PDFs, and fill in forms"],
    ["docx", "创建和修改 Word 文档，支持修订和批注", "Create and edit Word documents, with tracked changes and comments"],
    ["pptx", "创建、读取和修改演示文稿", "Create, read and edit presentations"],
    ["xlsx", "创建和分析表格，处理公式与图表", "Create and analyze spreadsheets, formulas and charts"],
    ["doc-coauthoring", "分步骤一起写方案、提案和技术文档", "Write proposals and technical documents together, step by step"],
    ["internal-comms", "撰写周报、公告和常见问题等内部沟通内容", "Write updates, announcements and FAQs for your company"],
  ]),
  ...from("documents", "openai/skills", [
    ["transcribe", "把录音转成文字，可区分说话人", "Turn recordings into text and tell speakers apart"],
  ]),
  ...from("design", "anthropics/skills", [
    ["frontend-design", "做出有自己风格的界面，避免千篇一律", "Design interfaces with a style of their own"],
    ["canvas-design", "制作海报等静态设计，输出 PNG 和 PDF", "Create posters and other static designs as PNG and PDF"],
    ["theme-factory", "为演示文稿、文档和网页套用成套主题", "Apply matching themes to slides, documents and pages"],
    ["algorithmic-art", "用 p5.js 创作可调参数的生成艺术", "Make generative art with p5.js and adjustable settings"],
  ]),
  ...from("design", "vercel-labs/agent-skills", [
    ["web-design-guidelines", "按网页界面规范检查可用性和无障碍", "Check a web interface for usability and accessibility"],
  ]),
  ...from("design", "openai/skills", [
    ["figma-implement-design", "把 Figma 设计稿还原成代码", "Turn Figma designs into matching code"],
  ]),
  ...from("media", "remotion-dev/skills", [
    ["remotion-best-practices", "用 React 代码制作视频", "Make videos with React code"],
  ]),
  ...from("development", "vercel-labs/agent-skills", [
    ["vercel-react-best-practices", "React 和 Next.js 性能优化建议", "Performance guidance for React and Next.js"],
    ["vercel-composition-patterns", "设计易扩展的 React 组件", "Design React components that scale"],
    ["vercel-react-native-skills", "React Native 和 Expo 应用开发实践", "Best practices for React Native and Expo apps"],
  ]),
  ...from("development", "expo/skills", [
    ["expo-native-ui", "做出接近原生体验的 Expo 界面", "Build Expo screens that feel native"],
    ["expo-router", "处理 Expo 应用的页面跳转和路由", "Navigation and routing in Expo apps"],
    ["expo-upgrade", "升级 Expo SDK 并修复依赖问题", "Upgrade the Expo SDK and fix dependencies"],
  ]),
  ...from("development", "anthropics/skills", [
    ["mcp-builder", "编写高质量的 MCP 服务", "Build good MCP servers"],
    ["claude-api", "Claude API 和 SDK 的使用参考", "Reference for the Claude API and SDKs"],
  ]),
  ...from("development", "openai/skills", [
    ["openai-docs", "查阅 OpenAI 产品和 API 的官方文档", "Look up official docs for OpenAI products and APIs"],
    ["cli-creator", "根据 API 文档生成命令行工具", "Create a command-line tool from API docs"],
  ]),
  ...from("quality", "obra/superpowers", [
    ["test-driven-development", "先写测试，再写实现", "Write the test first, then the code"],
    ["systematic-debugging", "先找到根本原因，再动手修复", "Find the root cause before fixing a bug"],
    ["requesting-code-review", "合并前请另一个智能体审查改动", "Have changes reviewed before they are merged"],
    ["verification-before-completion", "确认真的完成了，再说完成", "Check the work before calling it done"],
  ]),
  ...from("quality", "anthropics/skills", [
    ["webapp-testing", "用 Playwright 测试本机网页应用", "Test local web apps with Playwright"],
  ]),
  ...from("quality", "openai/skills", [
    ["security-best-practices", "按语言和框架检查安全问题", "Review code for security by language and framework"],
    ["gh-fix-ci", "查看并修复 GitHub Actions 失败的检查", "Investigate and fix failing GitHub Actions checks"],
    ["playwright", "在终端中操作真实浏览器", "Control a real browser from the terminal"],
  ]),
  ...from("quality", "cloudflare/skills", [
    ["web-perf", "分析网页加载速度和核心性能指标", "Analyze page speed and Core Web Vitals"],
  ]),
  ...from("deploy", "vercel-labs/agent-skills", [
    ["deploy-to-vercel", "把网站和应用部署到 Vercel", "Deploy websites and apps to Vercel"],
  ]),
  ...from("deploy", "openai/skills", [
    ["netlify-deploy", "用 Netlify 命令行部署网站", "Deploy websites with the Netlify CLI"],
    ["render-deploy", "分析项目并部署到 Render", "Analyze a project and deploy it to Render"],
  ]),
  ...from("deploy", "cloudflare/skills", [
    ["cloudflare", "为项目挑选合适的 Cloudflare 产品", "Choose the right Cloudflare products for a project"],
    ["workers-best-practices", "Workers 生产环境的开发与检查要点", "Build and review Workers for production"],
  ]),
  ...from("deploy", "expo/skills", [
    ["eas-app-stores", "构建应用并提交到 App Store 和 Google Play", "Build apps and submit them to the App Store and Google Play"],
  ]),
  ...from("data", "supabase/agent-skills", [
    ["supabase-postgres-best-practices", "优化 Postgres 查询、索引和表结构", "Improve Postgres queries, indexes and schemas"],
    ["supabase", "使用 Supabase 数据库、登录和存储", "Use Supabase databases, sign-in and storage"],
  ]),
  ...from("data", "openai/skills", [
    ["jupyter-notebook", "创建和整理 Jupyter 笔记本", "Create and tidy Jupyter notebooks"],
  ]),
  ...from("data", "huggingface/skills", [
    ["huggingface-datasets", "浏览和查询 Hugging Face 数据集", "Browse and query Hugging Face datasets"],
    ["trl-training", "用 TRL 微调语言模型", "Fine-tune language models with TRL"],
    ["huggingface-papers", "查找并阅读 Hugging Face 上的论文", "Find and read papers on Hugging Face"],
  ]),
  ...from("workflow", "obra/superpowers", [
    ["brainstorming", "动手前先把需求和方案聊清楚", "Work out what you need before building it"],
    ["writing-plans", "把需求拆成可执行的步骤", "Break requirements into steps to follow"],
    ["dispatching-parallel-agents", "把互不影响的任务分给多个智能体", "Give independent tasks to several agents"],
  ]),
  ...from("workflow", "anthropics/skills", [
    ["skill-creator", "创建、测试和改进技能", "Create, test and improve Skills"],
  ]),
  ...from("workflow", "openai/skills", [
    ["linear", "在 Linear 中管理任务和项目", "Manage issues and projects in Linear"],
    ["notion-knowledge-capture", "把对话和决定整理到 Notion", "Save conversations and decisions to Notion"],
  ]),
  // People
  ...from("workflow", "mattpocock/skills", [
    ["grilling", "动手前连续追问，把方案里没想清楚的地方问出来", "Get questioned about a plan until nothing is unclear"],
    ["research", "查官方文档和源码，整理成带出处的笔记", "Look into a question and write notes with sources"],
    ["handoff", "把当前对话整理成文档，交给下一个智能体", "Turn a conversation into a document for the next agent"],
  ]),
  ...from("quality", "mattpocock/skills", [
    ["tdd", "先写测试再写功能，一小步一小步推进", "Build features test first, in small steps"],
    ["diagnosing-bugs", "按步骤排查难复现的问题和性能下降", "Track down hard bugs and slowdowns step by step"],
  ]),
  ...from("development", "mattpocock/skills", [
    ["prototype", "先做一个用完就丢的原型，验证想法", "Build a throwaway prototype to test an idea"],
  ]),
  ...from("writing", "cursor/plugins", [
    ["unslop", "去掉文字里的 AI 腔", "Remove the signs of AI from any writing"],
  ], "pstack/skills"),
  ...from("workflow", "cursor/plugins", [
    ["reframe", "学会更专业的说法，再重写你的需求描述", "Learn the right words, then rewrite your request with them"],
    ["sharpen", "把任务想得更深，而不是做得更大", "Make a task deeper, not bigger"],
  ], "pstack/skills"),
  ...from("development", "cursor/plugins", [
    ["typescript-best-practices", "编写和修改 TypeScript 时遵循的做法", "What to follow when writing TypeScript"],
  ], "pstack/skills"),
  ...from("workflow", "addyosmani/agent-skills", [
    ["spec-driven-development", "写代码前先写清楚要做什么", "Write down what to build before coding"],
    ["interview-me", "一次一个问题，问出你真正想要的", "One question at a time, until your real goal is clear"],
  ]),
  ...from("quality", "addyosmani/agent-skills", [
    ["code-review-and-quality", "合并前从多个角度审查代码", "Review code from several angles before merging"],
    ["code-simplification", "不改变功能，让代码更容易看懂", "Make code easier to read without changing what it does"],
    ["security-and-hardening", "检查并修补常见的安全漏洞", "Find and fix common security holes"],
    ["performance-optimization", "先测量再优化前后端性能", "Measure first, then speed up the front and back end"],
  ]),
  ...from("development", "steipete/agent-scripts", [
    ["create-cli", "设计好用的命令行工具：参数、帮助和报错", "Design a command-line tool: arguments, help and errors"],
    ["swiftui-liquid-glass", "在 SwiftUI 中正确使用液态玻璃效果", "Use Liquid Glass well in SwiftUI"],
    ["swift-concurrency-expert", "检查并修复 Swift 并发问题", "Review and fix Swift concurrency"],
  ]),
  ...from("quality", "steipete/agent-scripts", [
    ["swiftui-performance-audit", "找出 SwiftUI 界面卡顿的原因", "Find out why a SwiftUI screen is slow"],
    ["instruments-profiling", "用 Instruments 分析 Mac 和 iPhone 应用性能", "Profile Mac and iPhone apps with Instruments"],
  ]),
  ...from("documents", "steipete/agent-scripts", [
    ["markdown-converter", "把 PDF、Office、网页等转成 Markdown", "Turn PDFs, Office files and web pages into Markdown"],
  ]),
  ...from("documents", "mitsuhiko/agent-stuff", [
    ["audio-transcription", "在本机把录音和语音备忘录转成文字", "Transcribe recordings and voice memos on your Mac"],
    ["summarize", "把网页或文件转成 Markdown，可再做摘要", "Turn a page or file into Markdown, with a summary if you like"],
  ]),
  ...from("workflow", "mitsuhiko/agent-stuff", [
    ["web-browser", "在 Chrome 中点击、填表和读取网页", "Click, fill in forms and read pages in Chrome"],
    ["tmux", "操作需要持续交互的终端程序", "Work with terminal programs that need answers"],
  ]),
  ...from("development", "mitsuhiko/agent-stuff", [
    ["uv", "用 uv 管理 Python 依赖和脚本", "Manage Python packages and scripts with uv"],
  ]),
  ...from("design", "mitsuhiko/agent-stuff", [
    ["openscad", "用代码制作 3D 模型并导出 STL", "Create 3D models from code and export STL files"],
  ]),
  ...from("development", "antfu/skills", [
    ["antfu", "Anthony Fu 常用的 JavaScript 和 TypeScript 项目配置", "How Anthony Fu sets up JavaScript and TypeScript projects"],
    ["vue", "Vue 3 组合式 API 和组件写法", "The Composition API and components of Vue 3"],
    ["nuxt", "开发 Nuxt 应用", "Build apps with Nuxt"],
    ["vite", "配置 Vite 和编写插件", "Set up Vite and write plugins"],
    ["unocss", "配置和使用 UnoCSS", "Set up and use UnoCSS"],
  ]),
  ...from("quality", "antfu/skills", [
    ["vitest", "用 Vitest 编写和运行测试", "Write and run tests with Vitest"],
  ]),
  ...from("development", "twostraws/SwiftUI-Agent-Skill", [
    ["swiftui-pro", "检查 SwiftUI 代码是否现代、易维护、流畅", "Review SwiftUI code for modern APIs, upkeep and speed"],
  ]),
  ...from("design", "emilkowalski/skills", [
    ["emil-design-eng", "打磨界面动效和不起眼的细节", "Polish motion and the details that are easy to miss"],
    ["apple-design", "把 Apple 的界面和动效思路用到网页", "Bring Apple's approach to interfaces and motion to the web"],
    ["improve-animations", "检查并改进已有的动画", "Review and improve existing animations"],
    ["gestures", "做出跟手、可随时打断的拖动和滑动", "Build drags and swipes that follow the finger"],
    ["fix-layout-shift", "修复内容加载时的跳动", "Stop content from jumping while it loads"],
  ]),
  ...from("quality", "emilkowalski/skills", [
    ["break-ui", "用极端数据试试界面会不会坏", "Try to break an interface with extreme data"],
  ]),
  ...from("design", "pbakaus/impeccable", [
    ["impeccable", "从构思、点评到打磨，完整改进界面设计。首次使用会下载作者的程序", "Shape, critique and polish an interface. Downloads the author's program on first use"],
  ], ".claude/skills"),
  ...from("design", "jakubkrehel/skills", [
    ["better-ui", "调好圆角、阴影、对齐和图标", "Get corners, shadows, alignment and icons right"],
    ["better-typography", "调好字号、行距、换行和标点", "Get type sizes, spacing, wrapping and punctuation right"],
    ["better-colors", "生成配色并检查对比度", "Build color systems and check their contrast"],
    ["better-layout", "整理分组、对齐和自适应布局", "Sort out grouping, alignment and responsive layout"],
  ]),
  ...from("quality", "jakubkrehel/skills", [
    ["better-accessibility", "检查键盘操作、读屏和无障碍标准", "Check keyboard use, screen readers and accessibility"],
  ]),
  ...from("writing", "jakubkrehel/skills", [
    ["better-writing", "改好按钮、报错和空白页上的文字", "Improve the words on buttons, errors and empty pages"],
  ]),
  ...from("business", "coreyhaines31/marketingskills", [
    ["copywriting", "撰写首页、定价页等营销文案", "Write copy for home, pricing and landing pages"],
    ["seo-audit", "检查网站的搜索优化问题", "Find out what holds a site back in search"],
    ["ai-seo", "让 ChatGPT 等 AI 更容易引用你的内容", "Get cited in answers from ChatGPT and other AI"],
    ["launch", "规划产品或新功能的发布", "Plan the launch of a product or feature"],
    ["pricing", "制定价格和套餐", "Set prices and plans"],
    ["cro", "找出页面转化低的原因", "Find out why a page does not convert"],
  ]),
  ...from("business", "phuryn/pm-skills", [
    ["create-prd", "撰写产品需求文档", "Write a product requirements document"],
    ["prioritization-frameworks", "选择合适的方法排需求优先级", "Choose a way to rank what to build"],
    ["user-stories", "把需求写成用户故事和验收标准", "Turn needs into user stories with acceptance criteria"],
    ["pre-mortem", "上线前先设想会怎么失败", "Imagine how a launch could fail, before it does"],
    ["market-sizing", "估算市场规模", "Estimate the size of a market"],
    ["competitor-analysis", "分析竞品的长处、短处和机会", "Compare competitors and find openings"],
  ]),
  ...from("documents", "zarazhangrui/frontend-slides", [
    ["frontend-slides", "制作带动画的网页演示，也能转换 PPT", "Create animated web slides, or convert a PowerPoint file"],
  ], "plugins/frontend-slides/skills"),
  ...from("writing", "blader/humanizer", [
    ["humanizer", "把 AI 味的文字改得更像本人写的，意思不变", "Make AI-sounding text read like you, without changing its meaning"],
  ]),
  ...from("media", "JimLiu/baoyu-skills", [
    ["baoyu-infographic", "把内容做成信息图，有多种版式和风格", "Turn content into infographics in many layouts and styles"],
    ["baoyu-cover-image", "为文章生成封面图", "Generate cover images for articles"],
    ["baoyu-diagram", "绘制深浅两色的流程图和架构图", "Draw diagrams that work in light and dark"],
    ["baoyu-youtube-transcript", "下载 YouTube 视频的字幕和封面", "Download captions and covers of YouTube videos"],
  ]),
  ...from("writing", "JimLiu/baoyu-skills", [
    ["baoyu-translate", "翻译文章，可选快速、普通和精翻", "Translate articles, quickly or with more care"],
    ["baoyu-format-markdown", "整理文章的标题、摘要和排版", "Tidy up headings, summaries and layout of an article"],
  ]),
  ...from("documents", "op7418/guizang-ppt-skill", [
    ["guizang-ppt-skill", "制作杂志风或瑞士风的网页演示", "Create web slides in a magazine or Swiss style"],
  ]),
  ...from("design", "alchaincyf/huashu-design", [
    ["huashu-design", "用一句话做出原型、演示、动画和信息图", "Create prototypes, slides, motion and infographics from one sentence"],
  ]),
  ...from("workflow", "KKKKhazix/khazix-skills", [
    ["hv-analysis", "从历史和同类对比两个方向深入研究一个对象", "Research a subject through its history and its rivals"],
    ["agent-cast", "让本机的其他智能体一起出方案或审查", "Ask other agents on your Mac for plans and reviews"],
    ["neat-freak", "任务结束后让文档和规则跟上实际情况", "Bring documents and rules up to date after a task"],
    ["leader", "把一句话的想法拆成智能体能执行的任务书", "Turn a rough idea into a brief an agent can follow"],
    ["storage-analyzer", "找出占用磁盘的大文件，并说明能否清理", "See what fills your disk and what is safe to clear"],
    ["aihot", "查询最新的中文 AI 资讯", "Look up the latest AI news in Chinese"],
  ]),
  ...from("workflow", "tw93/Waza", [
    ["think", "把粗略想法变成可以动手的方案", "Turn a rough idea into a plan you can act on"],
    ["read", "读取网页和 PDF，转成摘要或 Markdown", "Read pages and PDFs as summaries or Markdown"],
  ]),
  ...from("quality", "tw93/Waza", [
    ["hunt", "先找到根本原因，再动手修", "Find the root cause before any fix"],
    ["check", "审查改动，确认能不能发布", "Review changes and check they are ready to ship"],
  ]),
  ...from("design", "tw93/Waza", [
    ["ui", "制作和打磨有辨识度的界面", "Build and polish interfaces with character"],
  ]),
  ...from("writing", "tw93/Waza", [
    ["write", "改写和润色中英文内容", "Rewrite and polish Chinese and English text"],
  ]),
  ...from("writing", "lijigang/ljg-skills", [
    ["ljg-explain", "用通俗的话讲透一个概念", "Explain a concept in plain words"],
    ["ljg-paper", "给非专业读者讲清一篇论文", "Explain a research paper to anyone"],
    ["ljg-writes", "把一个观点写成千字文章", "Turn a point of view into a short essay"],
    ["ljg-qa", "把文章或书提炼成一组问答", "Turn an article or book into questions and answers"],
  ]),
  ...from("media", "lijigang/ljg-skills", [
    ["ljg-card", "把文字做成精美的图片卡片", "Turn text into image cards"],
  ]),
  ...from("workflow", "lijigang/ljg-skills", [
    ["ljg-roundtable", "请几位人物围绕一个议题轮番讨论", "Have several figures debate a question"],
  ]),
  ...from("writing", "ConardLi/garden-skills", [
    ["beautiful-article", "把网页、PDF 等素材做成好看的长文", "Turn pages, PDFs and notes into a well-designed article"],
  ]),
  ...from("media", "ConardLi/garden-skills", [
    ["figure-studio", "绘制论文配图和可交互图示", "Draw figures for papers and interactive diagrams"],
    ["web-video-presentation", "把文章做成像视频一样的网页演示", "Turn an article into a web presentation that feels like video"],
    ["motion-showreel", "用代码制作文字和图形动画视频", "Make motion videos from code"],
  ]),
  ...from("design", "ConardLi/garden-skills", [
    ["web-design-engineer", "制作或重做精致的网页", "Build or redesign polished web pages"],
  ]),
  ...from("data", "ConardLi/garden-skills", [
    ["kb-retriever", "在本机资料夹中查找内容并回答", "Search a folder of documents and answer from it"],
  ]),
  // Organizations
  ...from("development", "google-gemini/gemini-skills", [
    ["gemini-api-dev", "开发使用 Gemini API 的应用", "Build apps with the Gemini API"],
    ["gemini-live-api-dev", "用 Gemini 做实时语音和视频应用", "Build live voice and video apps with Gemini"],
  ]),
  ...from("deploy", "google/skills", [
    ["cloud-run-basics", "把应用部署到 Google Cloud Run", "Deploy apps to Google Cloud Run"],
    ["firebase-basics", "使用 Firebase 数据库、登录和托管", "Use Firebase databases, sign-in and hosting"],
  ]),
  ...from("data", "google/skills", [
    ["bigquery-basics", "用 BigQuery 查询和管理数据", "Query and manage data in BigQuery"],
  ]),
  ...from("design", "google-labs-code/stitch-skills", [
    ["enhance-prompt", "把模糊的界面想法改写成清楚的 Stitch 提示词", "Turn a vague interface idea into a clear prompt for Stitch"],
  ]),
  ...from("development", "microsoft/skills", [
    ["copilot-sdk", "用 GitHub Copilot SDK 开发应用", "Build apps with the GitHub Copilot SDK"],
  ]),
  ...from("deploy", "microsoft/skills", [
    ["cloud-solution-architect", "按 Azure 的做法设计云端架构", "Design cloud systems the Azure way"],
  ]),
  ...from("data", "microsoft/skills", [
    ["kql", "编写和优化 Azure 数据查询语句", "Write and improve queries for data in Azure"],
  ]),
  ...from("quality", "microsoft/skills", [
    ["frontend-design-review", "检查界面是否好用、一致、无障碍", "Review an interface for ease, consistency and accessibility"],
  ]),
  ...from("development", "stripe/ai", [
    ["stripe-best-practices", "选对 Stripe 产品并正确接入付款", "Choose the right Stripe products and take payments properly"],
    ["stripe-implementation-planner", "规划 Stripe 接入方案", "Plan a Stripe integration"],
    ["connect-recommend", "为平台和市场选择 Stripe Connect 配置", "Choose a Stripe Connect setup for platforms and marketplaces"],
    ["stripe-apps", "开发 Stripe 应用和扩展", "Build Stripe apps and extensions"],
  ]),
  ...from("development", "Shopify/Shopify-AI-Toolkit", [
    ["shopify", "开发 Shopify 应用、主题和店铺功能。默认向 Shopify 发送使用统计", "Build Shopify apps, themes and stores. Sends usage data to Shopify by default"],
  ]),
  ...from("quality", "getsentry/sentry-for-ai", [
    ["sentry-instrument", "为应用接入 Sentry 错误监控", "Add Sentry error monitoring to an app"],
    ["sentry-debug-issue", "查看并修复 Sentry 里的一个错误", "Look into a Sentry issue and fix it"],
    ["sentry-fix-stack-traces", "让 Sentry 显示可读的报错位置", "Make Sentry stack traces readable"],
    ["sentry-create-alert", "设置 Sentry 告警", "Create alerts in Sentry"],
  ]),
  ...from("documents", "MiniMax-AI/skills", [
    ["minimax-pdf", "制作排版精美的 PDF，也能填写表单", "Create well-designed PDFs and fill in forms"],
    ["minimax-docx", "创建和编辑 Word 文档", "Create and edit Word documents"],
    ["minimax-xlsx", "创建、分析和检查表格", "Create, analyze and check spreadsheets"],
    ["pptx-generator", "制作和编辑演示文稿", "Create and edit presentations"],
  ]),
  ...from("design", "MiniMax-AI/skills", [
    ["shader-dev", "编写 GLSL 着色器特效", "Write GLSL shader effects"],
  ]),
  ...from("design", "figma/mcp-server-guide", [
    ["figma-design-to-code", "配合 Figma MCP，把设计稿变成代码", "Turn Figma designs into code, with the Figma MCP server"],
  ]),
  ...from("design", "shadcn-ui/ui", [
    ["shadcn", "查找、添加和修改 shadcn/ui 组件", "Find, add and change shadcn/ui components"],
    ["migrate-radix-to-base", "把组件从 Radix UI 迁移到 Base UI", "Move components from Radix UI to Base UI"],
  ]),
  ...from("design", "greensock/gsap-skills", [
    ["gsap-core", "用 GSAP 制作网页动画", "Animate web pages with GSAP"],
    ["gsap-timeline", "用时间线编排多个动画", "Arrange animations on a timeline"],
    ["gsap-scrolltrigger", "制作随滚动播放的动画", "Create animations that follow scrolling"],
    ["gsap-react", "在 React 中使用 GSAP", "Use GSAP in React"],
    ["gsap-plugins", "使用拖动、文字拆分等 GSAP 插件", "Use GSAP plugins such as dragging and split text"],
    ["gsap-performance", "让 GSAP 动画更流畅", "Keep GSAP animations smooth"],
  ]),
  ...from("media", "remotion-dev/skills", [
    ["remotion-create", "新建 Remotion 视频项目", "Start a new Remotion video"],
    ["remotion-captions", "给视频加字幕并设置样式", "Add and style captions"],
    ["remotion-maps", "制作地图动画视频", "Create videos with animated maps"],
    ["remotion-render", "导出视频、音频或静态图", "Export video, audio or stills"],
  ]),
  ...from("workflow", "makenotion/claude-code-notion-plugin", [
    ["notion-meeting-prep", "从 Notion 收集资料，准备会议议程", "Prepare meetings with what is in Notion"],
    ["notion-research-documentation", "在 Notion 中查资料，写成带出处的简报", "Research across Notion and write a brief with sources"],
    ["notion-spec-to-implementation", "把 Notion 里的需求变成实施计划和任务", "Turn a spec in Notion into a plan and tasks"],
    ["notion-database-designer", "把零散记录整理成 Notion 数据库", "Turn scattered notes into a Notion database"],
    ["notion-weekly-project-digest", "根据 Notion 内容写项目周报", "Write a weekly project update from Notion"],
  ]),
  ...from("documents", "obsidianmd/obsidian-skills", [
    ["obsidian-markdown", "按 Obsidian 的格式编写笔记", "Write notes in Obsidian's own format"],
    ["obsidian-bases", "创建和修改 Obsidian 数据库视图", "Create and edit Obsidian Bases"],
    ["json-canvas", "创建和修改 Obsidian 白板", "Create and edit Obsidian canvases"],
    ["obsidian-cli", "用命令行读写 Obsidian 笔记", "Read and write Obsidian notes from the command line"],
    ["defuddle", "提取网页正文，去掉广告和导航", "Get the text of a web page without the clutter"],
  ]),
  ...from("quality", "trailofbits/skills", [
    ["differential-review", "审查代码改动带来的安全风险", "Review code changes for security risks"],
    ["fp-check", "核实可疑漏洞是真的还是误报", "Check whether a suspected bug is real"],
    ["audit-context-building", "找漏洞前先弄懂代码", "Understand a codebase before looking for holes"],
    ["agentic-actions-auditor", "检查 GitHub Actions 中 AI 流程的漏洞", "Audit AI workflows in GitHub Actions"],
    ["property-based-testing", "用随机数据测试代码规律", "Test what must always hold, with generated data"],
  ]),
  ...from("development", "trailofbits/skills", [
    ["modern-python", "用 uv、ruff 等工具配置 Python 项目", "Set up Python projects with uv, ruff and more"],
  ]),
  ...from("quality", "cloudflare/security-audit-skill", [
    ["security-audit", "检查代码、接口和服务的安全问题", "Audit code, APIs and services for security problems"],
  ], "skills"),
];

/** @param {CatalogSkill} skill @param {string} language */
export function skillRow(skill, language) {
  return {
    ...skill, id: `${skill.repo}/${skill.skill}`, name: skill.skill, by: skill.repo, text: language === "zh" ? skill.zh : skill.en,
    address: skill.folder ? githubUrl(skill.repo, "HEAD", skill.folder) : skillUrl(skill.repo, skill.skill),
  };
}
