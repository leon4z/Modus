// Purpose: MCP servers chosen by Modus, by what they are for. They come with the app, so the page
// needs no download to show them. `scripts/check-discover-catalog.js` checks that they still answer.

export const SERVER_CATEGORIES = ["code", "browser", "database", "cloud", "teamwork", "search"];

/**
 * What the user can fill in. The value is written between `before` and `after`.
 * @typedef {{ place: "header" | "env", name: string, description: string, secret: boolean, required: boolean, before: string, after: string }} Input
 * One way to run a server.
 * @typedef {{ transport: string, url: string, command: string, args: string[], headers: Record<string, string>, env: Record<string, string>, inputs: Input[] }} Way
 * @typedef {{ id: string, name: string, title: string, repo: string, homepage: string, category: string, zh: string, en: string, login: boolean, ways: Way[] }} CatalogServer
 */

const NOTHING = { url: "", command: "", args: [], headers: {}, env: {}, inputs: [] };

/** @param {string} url @param {Input[]} [inputs] @returns {Way} */
const online = (url, inputs = []) => ({ ...NOTHING, transport: "http", url, inputs });
/** @param {string[]} args @param {Input[]} [inputs] @returns {Way} */
const npx = (args, inputs = []) => ({ ...NOTHING, transport: "stdio", command: "npx", args: ["-y", ...args], inputs });
/** @param {"header" | "env"} place @param {string} name @param {{ required?: boolean, before?: string, description?: string }} [more] @returns {Input} */
const key = (place, name, { required = false, before = "", description = "" } = {}) => ({ place, name, description, secret: true, required, before, after: "" });

/**
 * @param {string} category @param {string} name @param {string} title @param {string} repo @param {string} homepage
 * @param {string} zh @param {string} en @param {Way[]} ways @param {{ login?: boolean }} [more] `login`: the agent opens a browser to sign in.
 * @returns {CatalogServer}
 */
const server = (category, name, title, repo, homepage, zh, en, ways, { login = false } = {}) =>
  ({ id: name, name, title, repo, homepage, category, zh, en, ways, login });
const LOGIN = { login: true };

/** @type {CatalogServer[]} */
export const SERVERS = [
  server("code", "context7", "Context7", "upstash/context7", "https://context7.com", "查询各种开发库的最新文档和示例", "Look up current documentation and examples for libraries", [
    online("https://mcp.context7.com/mcp", [key("header", "Authorization")]),
    npx(["@upstash/context7-mcp"], [key("env", "CONTEXT7_API_KEY")]),
  ]),
  server("code", "github", "GitHub", "github/github-mcp-server", "https://github.com/settings/personal-access-tokens", "管理仓库、议题、拉取请求和工作流", "Work with repositories, issues, pull requests and workflows", [
    online("https://api.githubcopilot.com/mcp/", [key("header", "Authorization", { required: true, before: "Bearer ", description: "Personal access token" })]),
  ]),
  server("code", "deepwiki", "DeepWiki", "", "https://deepwiki.com", "了解 GitHub 公开仓库的结构和用法", "Understand how public GitHub repositories work", [online("https://mcp.deepwiki.com/mcp")]),
  server("code", "grep", "Grep", "", "https://grep.app", "在 GitHub 公开仓库中搜索代码", "Search code across public GitHub repositories", [online("https://mcp.grep.app")]),
  server("code", "microsoft-learn", "Microsoft Learn", "MicrosoftDocs/mcp", "https://learn.microsoft.com/training/support/mcp", "查询微软官方文档和代码示例", "Search Microsoft's documentation and code samples", [online("https://learn.microsoft.com/api/mcp")]),
  server("code", "openai-docs", "OpenAI Docs", "", "https://developers.openai.com", "查询 OpenAI 开发者文档", "Search OpenAI's developer documentation", [online("https://developers.openai.com/mcp")]),
  server("code", "next-devtools", "Next.js DevTools", "vercel/next-devtools-mcp", "https://nextjs.org/docs", "检查运行中的 Next.js 应用，查询文档", "Inspect a running Next.js app and look up its documentation", [npx(["next-devtools-mcp@latest"])]),
  server("code", "shadcn", "shadcn/ui", "shadcn-ui/ui", "https://ui.shadcn.com/docs/mcp", "查找并添加 shadcn/ui 组件", "Find and add shadcn/ui components", [npx(["shadcn@latest", "mcp"])]),
  server("code", "svelte", "Svelte", "sveltejs/ai-tools", "https://svelte.dev/docs/mcp", "查询 Svelte 文档，检查组件代码", "Search Svelte's documentation and check components", [online("https://mcp.svelte.dev/mcp")]),
  server("code", "astro-docs", "Astro Docs", "", "https://docs.astro.build", "查询 Astro 官方文档", "Search Astro's documentation", [online("https://mcp.docs.astro.build/mcp")]),
  server("browser", "chrome-devtools", "Chrome DevTools", "ChromeDevTools/chrome-devtools-mcp", "", "在 Chrome 中调试网页、分析性能", "Debug pages and analyze performance in Chrome", [npx(["chrome-devtools-mcp@latest"])]),
  server("browser", "playwright", "Playwright", "microsoft/playwright-mcp", "https://playwright.dev", "操作浏览器，测试网页", "Control a browser and test pages", [npx(["@playwright/mcp@latest"])]),
  server("database", "supabase", "Supabase", "supabase/mcp", "https://supabase.com/docs/guides/getting-started/mcp", "管理 Supabase 项目和数据库", "Manage Supabase projects and databases", [online("https://mcp.supabase.com/mcp")], LOGIN),
  server("database", "neon", "Neon", "neondatabase/mcp-server-neon", "https://neon.com/docs/ai/neon-mcp-server", "管理 Neon Postgres 数据库", "Manage Neon Postgres databases", [online("https://mcp.neon.tech/mcp")], LOGIN),
  server("database", "mongodb", "MongoDB", "mongodb-js/mongodb-mcp-server", "", "查询 MongoDB 数据库（只读）", "Query MongoDB databases, read-only", [
    npx(["mongodb-mcp-server@latest", "--readOnly"], [key("env", "MDB_MCP_CONNECTION_STRING", { required: true, description: "mongodb+srv://…" })]),
  ]),
  server("database", "dbhub", "DBHub", "bytebase/dbhub", "https://dbhub.ai", "连接 Postgres、MySQL、SQLite 等数据库", "Connect to Postgres, MySQL, SQLite and other databases", [
    npx(["@bytebase/dbhub@latest", "--transport", "stdio"], [key("env", "DSN", { required: true, description: "postgres://user:password@localhost:5432/db" })]),
  ]),
  server("database", "hugging-face", "Hugging Face", "huggingface/hf-mcp-server", "https://huggingface.co/settings/mcp", "搜索模型、数据集、论文和应用", "Search models, datasets, papers and apps", [
    online("https://huggingface.co/mcp", [key("header", "Authorization", { before: "Bearer ", description: "Access token" })]),
  ]),
  server("cloud", "cloudflare-docs", "Cloudflare Docs", "cloudflare/mcp-server-cloudflare", "https://developers.cloudflare.com", "查询 Cloudflare 官方文档", "Search Cloudflare's documentation", [online("https://docs.mcp.cloudflare.com/mcp")]),
  server("cloud", "cloudflare", "Cloudflare", "cloudflare/mcp", "https://developers.cloudflare.com", "管理 Cloudflare 上的服务", "Manage services on Cloudflare", [online("https://mcp.cloudflare.com/mcp")], LOGIN),
  server("cloud", "netlify", "Netlify", "netlify/netlify-mcp", "https://docs.netlify.com", "创建、部署和管理 Netlify 网站", "Create, deploy and manage Netlify sites", [online("https://netlify-mcp.netlify.app/mcp")], LOGIN),
  server("cloud", "sentry", "Sentry", "getsentry/toolkit", "https://mcp.sentry.dev", "查看线上错误，分析原因", "Look into production errors and their causes", [online("https://mcp.sentry.dev/mcp")], LOGIN),
  server("cloud", "posthog", "PostHog", "PostHog/posthog", "https://posthog.com/docs/model-context-protocol", "查看产品数据、实验和功能开关", "Explore product analytics, experiments and feature flags", [online("https://mcp.posthog.com/mcp")], LOGIN),
  server("cloud", "stripe", "Stripe", "stripe/ai", "https://docs.stripe.com/mcp", "管理 Stripe 客户和付款，查询文档", "Manage Stripe customers and payments, and search the documentation", [online("https://mcp.stripe.com")], LOGIN),
  server("teamwork", "notion", "Notion", "makenotion/notion-mcp-server", "https://developers.notion.com/docs/mcp", "搜索、读取和编辑 Notion 页面", "Search, read and edit Notion pages", [online("https://mcp.notion.com/mcp")], LOGIN),
  server("teamwork", "linear", "Linear", "", "https://linear.app/docs/mcp", "管理 Linear 任务和项目", "Manage Linear issues and projects", [online("https://mcp.linear.app/mcp")], LOGIN),
  server("teamwork", "atlassian", "Atlassian", "atlassian/atlassian-mcp-server", "https://www.atlassian.com/platform/remote-mcp-server", "管理 Jira 任务和 Confluence 页面", "Work with Jira issues and Confluence pages", [online("https://mcp.atlassian.com/v2/mcp")], LOGIN),
  server("search", "exa", "Exa", "exa-labs/exa-mcp-server", "https://dashboard.exa.ai/api-keys", "搜索网页并读取内容", "Search the web and read pages", [online("https://mcp.exa.ai/mcp", [key("header", "x-api-key")])]),
  server("search", "tavily", "Tavily", "tavily-ai/tavily-mcp", "https://app.tavily.com", "搜索网页，提取和整理内容", "Search the web and extract content", [online("https://mcp.tavily.com/mcp/")], LOGIN),
  server("search", "firecrawl", "Firecrawl", "firecrawl/firecrawl-mcp-server", "https://www.firecrawl.dev/app/api-keys", "抓取网页，转换成便于阅读的文本", "Turn web pages into clean text", [
    npx(["firecrawl-mcp"], [key("env", "FIRECRAWL_API_KEY", { required: true })]),
  ]),
  server("search", "brave-search", "Brave Search", "brave/brave-search-mcp-server", "https://api-dashboard.search.brave.com", "用 Brave 搜索网页、新闻和图片", "Search the web, news and images with Brave", [
    npx(["@brave/brave-search-mcp-server"], [key("env", "BRAVE_API_KEY", { required: true })]),
  ]),
];

/** @param {CatalogServer} server @param {string} language */
export function serverRow(server, language) {
  return {
    server, id: server.id, name: server.title, by: server.repo.split("/")[0] || new URL(server.homepage).hostname,
    text: language === "zh" ? server.zh : server.en, category: server.category,
  };
}
