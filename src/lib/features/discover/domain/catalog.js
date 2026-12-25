// Purpose: Skills chosen by Modus, by what they are for. They come with the app, so the page needs no
// download to show them. `scripts/check-discover-catalog.js` checks that they still exist.

export const CATEGORIES = ["documents", "design", "development", "quality", "deploy", "data", "workflow"];

/**
 * @typedef {{ repo: string, skill: string, category: string, zh: string, en: string }} CatalogSkill
 */

/** @param {string} category @param {string} repo @param {[string, string, string][]} skills @returns {CatalogSkill[]} */
const from = (category, repo, skills) => skills.map(([skill, zh, en]) => ({ repo, skill, category, zh, en }));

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
  ...from("design", "remotion-dev/skills", [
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
];
