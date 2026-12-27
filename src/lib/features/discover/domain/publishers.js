// Purpose: People and organizations chosen by Modus, and what each of them publishes. Written by hand, because
// the plugin lists often leave out the author. `scripts/check-discover-catalog.js` checks that it still exists.
import { CATALOG } from "./catalog.js";
import { SERVERS } from "./serverCatalog.js";

/** How many skills a page shows. The rest is in the repository. */
const MOST_SKILLS = 6;

/**
 * `repos` are the repositories the publisher owns, or a folder in one that belongs to somebody else.
 * `browse` opens everything in a repository, when there is more than the page shows.
 * `overlap` means that the plugins bring the same skills or servers again.
 * `kits` only work as a whole and have their own installer, so Modus shows how to run it.
 * `commands` is for kits that a few lines install, typed into the agent.
 * @typedef {{ name: string, url: string, repo: string, zh: string, en: string, commands?: { agent: string, lines: string[] }[] }} Kit
 * @typedef {{
 *   id: string, name: string, handle: string, kind: "person" | "organization", zh: string, en: string, website: string, github: string,
 *   repos: string[], browse: string, servers: string[], plugins: Record<string, string[]>, overlap: boolean, kits: Kit[],
 * }} Publisher
 */

/**
 * @param {Publisher["kind"]} kind @param {string} github @param {string} name @param {string} handle @param {string} website
 * @param {string} zh @param {string} en @param {Partial<Publisher>} more @returns {Publisher}
 */
const publisher = (kind, github, name, handle, website, zh, en, more) => ({
  id: github.toLowerCase(), kind, github, name, handle: handle || github, website, zh, en,
  repos: [], browse: "", servers: [], plugins: {}, overlap: false, kits: [], ...more,
});
/** @param {[string, string, string, string, string, string, Partial<Publisher>]} rest */
const person = (...rest) => publisher("person", ...rest);
/** @param {[string, string, string, string, string, string, Partial<Publisher>]} rest */
const organization = (...rest) => publisher("organization", ...rest);

/** @type {Publisher[]} */
export const PUBLISHERS = [
  person("mattpocock", "Matt Pocock", "", "https://www.aihero.dev", "TypeScript 讲师，公开了自己每天在用的开发技能", "TypeScript teacher, sharing the skills behind everyday work", {
    repos: ["mattpocock/skills"], browse: "mattpocock/skills", plugins: { "claude-code": ["mattpocock-skills"] }, overlap: true,
  }),
  person("poteto", "Lauren Tan", "poteto · 土豆姐", "https://x.com/poteto", "React 编译器核心团队成员，pstack 的作者", "Member of the React Compiler team and author of pstack", {
    repos: ["cursor/plugins/pstack"], browse: "https://github.com/cursor/plugins/tree/HEAD/pstack/skills",
    kits: [{
      name: "pstack", repo: "cursor/plugins", url: "https://github.com/cursor/plugins/tree/main/pstack#install",
      zh: "一整套互相配合的开发技能，为 Cursor 编写，也支持 Claude Code", en: "Development skills that work together, made for Cursor and also for Claude Code",
      commands: [{ agent: "Claude Code", lines: ["/plugin marketplace add cursor/plugins", "/plugin install pstack@cursor-plugins"] }, { agent: "Cursor", lines: ["/add-plugin pstack"] }],
    }],
  }),
  person("obra", "Jesse Vincent", "", "https://blog.fsck.com", "Superpowers 的作者，把开发过程拆成一套固定步骤", "Author of Superpowers, which turns development into fixed steps", {
    repos: ["obra/superpowers"], browse: "obra/superpowers", plugins: { "claude-code": ["superpowers"], codex: ["superpowers"] }, overlap: true,
  }),
  person("addyosmani", "Addy Osmani", "", "https://addyosmani.com", "长期写作和分享网页性能与工程实践", "Writes about web performance and engineering practice", {
    repos: ["addyosmani/agent-skills"], browse: "addyosmani/agent-skills",
  }),
  person("garrytan", "Garry Tan", "", "https://blog.garrytan.com", "Y Combinator 总裁，gstack 的作者", "President of Y Combinator and author of gstack", {
    kits: [{
      name: "gstack", repo: "garrytan/gstack", url: "https://github.com/garrytan/gstack#readme",
      zh: "从构思、评审到测试、发布的一整套技能", en: "Skills that go from an idea through review and testing to release",
    }],
  }),
  person("steipete", "Peter Steinberger", "", "https://steipete.me", "OpenClaw 的作者，长期开发 Mac 和 iPhone 应用", "Creator of OpenClaw and a longtime Mac and iPhone developer", {
    repos: ["steipete/agent-scripts"], browse: "steipete/agent-scripts",
  }),
  person("mitsuhiko", "Armin Ronacher", "", "https://lucumr.pocoo.org", "Python 网页框架 Flask 的作者", "Creator of Flask, the Python web framework", {
    repos: ["mitsuhiko/agent-stuff"], browse: "mitsuhiko/agent-stuff",
  }),
  person("antfu", "Anthony Fu", "", "https://antfu.me", "Vue、Vite 和 Nuxt 生态的活跃开发者，Vitest 和 UnoCSS 的作者", "Open source developer around Vue, Vite and Nuxt, and creator of Vitest and UnoCSS", {
    repos: ["antfu/skills"], browse: "antfu/skills",
  }),
  person("twostraws", "Paul Hudson", "", "https://www.hackingwithswift.com", "Swift 教程网站 Hacking with Swift 的作者", "Creator of Hacking with Swift", {
    repos: ["twostraws/SwiftUI-Agent-Skill"],
  }),
  person("emilkowalski", "Emil Kowalski", "", "https://emilkowal.ski", "专注界面动效，Sonner 和 Vaul 的作者", "Focuses on interface motion, creator of Sonner and Vaul", {
    repos: ["emilkowalski/skills"], browse: "emilkowalski/skills",
  }),
  person("pbakaus", "Paul Bakaus", "", "https://www.paulbakaus.com", "jQuery UI 的作者，用 Impeccable 改进智能体的设计", "Creator of jQuery UI and of Impeccable, which improves how agents design", {
    repos: ["pbakaus/impeccable"],
  }),
  person("jakubkrehel", "Jakub Krehel", "", "https://jakub.kr", "分享界面细节的设计工程师", "Design engineer who shares the details of interfaces", {
    repos: ["jakubkrehel/skills"], browse: "jakubkrehel/skills",
  }),
  person("coreyhaines31", "Corey Haines", "", "https://corey.co", "面向软件产品的营销人，公开了自己的营销技能", "Marketer for software products, sharing a full set of marketing skills", {
    repos: ["coreyhaines31/marketingskills"], browse: "coreyhaines31/marketingskills",
  }),
  person("phuryn", "Paweł Huryn", "", "https://www.productcompass.pm", "产品通讯 The Product Compass 的作者", "Author of The Product Compass, a newsletter for product managers", {
    repos: ["phuryn/pm-skills"], browse: "phuryn/pm-skills",
  }),
  person("zarazhangrui", "Zara Zhang", "", "https://www.zarazhang.com", "常分享 AI 使用经验，做了网页演示技能", "Shares how to work with AI and made a skill for web slides", {
    repos: ["zarazhangrui/frontend-slides"],
  }),
  person("blader", "Siqi Chen", "", "https://x.com/blader", "Humanizer 的作者，让 AI 写的文字更自然", "Author of Humanizer, which makes AI writing sound natural", {
    repos: ["blader/humanizer"],
  }),
  person("JimLiu", "宝玉", "Jim Liu · dotey", "https://x.com/dotey", "长期翻译和分享 AI 内容，技能多用于写作和配图", "Translates and shares AI content, with skills for writing and images", {
    repos: ["JimLiu/baoyu-skills"], browse: "JimLiu/baoyu-skills",
  }),
  person("op7418", "歸藏", "", "https://x.com/op7418", "产品设计师，关注 AI 工具和视觉创作", "Product designer who covers AI tools and visual work", {
    repos: ["op7418/guizang-ppt-skill"],
  }),
  person("alchaincyf", "花叔", "", "https://x.com/AlchainHust", "不写代码做产品的 AI 创作者，花叔 Design 的作者", "Builds products with AI and without writing code", {
    repos: ["alchaincyf/huashu-design"],
  }),
  person("KKKKhazix", "数字生命卡兹克", "", "", "AI 自媒体作者，技能偏研究、协作和日常整理", "Writes about AI in Chinese, with skills for research, teamwork and tidying up", {
    repos: ["KKKKhazix/khazix-skills"], browse: "KKKKhazix/khazix-skills",
  }),
  person("tw93", "Tw93", "", "https://tw93.fun", "Pake 和 Mole 的作者，技能简洁、贴近日常开发", "Creator of Pake and Mole, with plain skills for daily development", {
    repos: ["tw93/Waza"], browse: "tw93/Waza",
  }),
  person("lijigang", "李继刚", "", "https://www.lijigang.com", "以提示词创作闻名，技能偏阅读、思考和写作", "Known for prompt writing, with skills for reading, thinking and writing", {
    repos: ["lijigang/ljg-skills"], browse: "lijigang/ljg-skills",
  }),
  person("ConardLi", "ConardLi", "code 秘密花园", "https://mmh1.top", "分享 AI 教程，技能偏文章、图示和视频", "Shares AI tutorials, with skills for articles, figures and video", {
    repos: ["ConardLi/garden-skills"], browse: "ConardLi/garden-skills",
  }),
  organization("anthropics", "Anthropic", "", "https://www.anthropic.com", "Claude 的开发公司", "The company behind Claude", {
    repos: ["anthropics/skills"], browse: "anthropics/skills",
    plugins: { "claude-code": ["feature-dev", "code-review", "claude-md-management", "claude-code-setup", "security-guidance", "hookify"] },
  }),
  organization("openai", "OpenAI", "", "https://openai.com", "ChatGPT 和 Codex 的开发公司", "The company behind ChatGPT and Codex", {
    repos: ["openai/skills"], browse: "openai/skills", servers: ["openai-docs"],
    plugins: { codex: ["openai-developers", "build-web-apps", "build-ios-apps", "build-macos-apps", "codex-security", "product-design"] },
  }),
  organization("google", "Google", "", "https://developers.google.com", "Gemini、Chrome 和 Google Cloud 的开发公司", "The company behind Gemini, Chrome and Google Cloud", {
    repos: ["google/skills", "google-gemini/gemini-skills", "google-labs-code/stitch-skills"], browse: "google/skills", servers: ["chrome-devtools"],
    plugins: { "claude-code": ["modern-web-guidance", "firebase", "bigquery-data-analytics"] },
  }),
  organization("microsoft", "Microsoft", "", "https://learn.microsoft.com", "Azure、Windows 和 VS Code 的开发公司", "The company behind Azure, Windows and VS Code", {
    repos: ["microsoft/skills"], browse: "microsoft/skills", servers: ["microsoft-learn", "playwright"], plugins: { "claude-code": ["microsoft-docs", "azure"] }, overlap: true,
  }),
  organization("vercel", "Vercel", "", "https://vercel.com", "Next.js 的开发公司，提供网站部署", "The company behind Next.js, for deploying websites", {
    repos: ["vercel-labs/agent-skills"], browse: "vercel-labs/agent-skills", servers: ["next-devtools"], plugins: { "claude-code": ["vercel"], codex: ["vercel"] }, overlap: true,
  }),
  organization("cloudflare", "Cloudflare", "", "https://www.cloudflare.com", "提供网站加速、安全防护和 Workers 云端开发", "Speeds up and protects websites, and runs code with Workers", {
    repos: ["cloudflare/skills", "cloudflare/security-audit-skill"], browse: "cloudflare/skills", servers: ["cloudflare-docs", "cloudflare"],
    plugins: { "claude-code": ["cloudflare"], codex: ["cloudflare"] }, overlap: true,
  }),
  organization("supabase", "Supabase", "", "https://supabase.com", "基于 Postgres 的数据库和后端服务", "Databases and backends built on Postgres", {
    repos: ["supabase/agent-skills"], servers: ["supabase"], plugins: { "claude-code": ["supabase"], codex: ["supabase"] }, overlap: true,
  }),
  organization("huggingface", "Hugging Face", "", "https://huggingface.co", "分享 AI 模型、数据集和论文的社区", "The community for AI models, datasets and papers", {
    repos: ["huggingface/skills"], browse: "huggingface/skills", servers: ["hugging-face"], plugins: { "claude-code": ["huggingface-skills"] }, overlap: true,
  }),
  organization("expo", "Expo", "", "https://expo.dev", "用 React Native 开发和上架手机应用", "Build and ship phone apps with React Native", {
    repos: ["expo/skills"], browse: "expo/skills", plugins: { "claude-code": ["expo"], codex: ["expo"] }, overlap: true,
  }),
  organization("stripe", "Stripe", "", "https://docs.stripe.com", "在线收款和订阅服务", "Payments and subscriptions online", {
    repos: ["stripe/ai"], browse: "stripe/ai", servers: ["stripe"], plugins: { "claude-code": ["stripe"], codex: ["stripe"] }, overlap: true,
  }),
  organization("Shopify", "Shopify", "", "https://shopify.dev", "开网店用的平台", "The platform for online stores", {
    repos: ["Shopify/Shopify-AI-Toolkit"], plugins: { "claude-code": ["shopify-ai-toolkit", "liquid-skills"], codex: ["shopify"] }, overlap: true,
  }),
  organization("getsentry", "Sentry", "", "https://sentry.io", "监控应用报错和性能", "Monitors errors and performance of apps", {
    repos: ["getsentry/sentry-for-ai"], browse: "getsentry/sentry-for-ai", servers: ["sentry"], plugins: { "claude-code": ["sentry", "sentry-cli"] }, overlap: true,
  }),
  organization("MiniMax-AI", "MiniMax", "", "https://www.minimax.io", "MiniMax 系列模型的开发公司，技能偏办公文档", "The company behind the MiniMax models, with skills for office documents", {
    repos: ["MiniMax-AI/skills"], browse: "MiniMax-AI/skills",
  }),
  organization("figma", "Figma", "", "https://www.figma.com", "多人协作的界面设计工具", "The tool for designing interfaces together", {
    repos: ["figma/mcp-server-guide"], plugins: { "claude-code": ["figma"], codex: ["figma"] }, overlap: true,
  }),
  organization("shadcn-ui", "shadcn/ui", "", "https://ui.shadcn.com", "可以直接放进项目里修改的界面组件", "Interface components you copy into a project and change", {
    repos: ["shadcn-ui/ui"], servers: ["shadcn"],
  }),
  organization("greensock", "GSAP", "greensock", "https://gsap.com", "制作网页动画的工具库", "The library for animation on the web", {
    repos: ["greensock/gsap-skills"], browse: "greensock/gsap-skills",
  }),
  organization("remotion-dev", "Remotion", "", "https://www.remotion.dev", "用 React 代码制作视频", "Make videos with React code", {
    repos: ["remotion-dev/skills"], browse: "remotion-dev/skills", plugins: { codex: ["remotion"] }, overlap: true,
  }),
  organization("heygen-com", "HeyGen", "", "https://www.heygen.com", "AI 视频公司，HyperFrames 能用网页代码制作视频", "An AI video company whose HyperFrames turns web code into video", {
    plugins: { "claude-code": ["hyperframes"], codex: ["hyperframes"] },
  }),
  organization("makenotion", "Notion", "", "https://www.notion.com", "笔记、文档和团队知识库", "Notes, documents and team knowledge", {
    repos: ["makenotion/claude-code-notion-plugin"], browse: "makenotion/claude-code-notion-plugin", servers: ["notion"],
    plugins: { "claude-code": ["notion"], codex: ["notion"] }, overlap: true,
  }),
  organization("larksuite", "飞书 Lark", "", "https://www.feishu.cn", "团队沟通、文档和表格", "Team chat, documents and spreadsheets", {
    kits: [{
      name: "lark-cli", repo: "larksuite/cli", url: "https://github.com/larksuite/cli#readme",
      zh: "命令行工具和配套技能，让智能体处理飞书消息、文档、表格和日历", en: "A command-line tool with skills for messages, documents, sheets and calendars in Lark",
    }],
  }),
  organization("obsidianmd", "Obsidian", "", "https://obsidian.md", "把笔记存成本机文件的笔记应用", "The notes app that keeps your notes as files on your Mac", {
    repos: ["obsidianmd/obsidian-skills"], browse: "obsidianmd/obsidian-skills",
  }),
  organization("trailofbits", "Trail of Bits", "", "https://www.trailofbits.com", "安全审计公司，公开了自己的检查方法", "A security firm that shares how it reviews code", {
    repos: ["trailofbits/skills"], browse: "trailofbits/skills",
  }),
];

/** @param {{ repo: string, folder: string }} skill */
export function publisherOfSkill({ repo, folder }) {
  const path = `${repo}/${folder}/`;
  return PUBLISHERS.find((one) => one.repos.some((own) => path.startsWith(`${own}/`)));
}

/** @param {string} id */
export function publisherOfServer(id) {
  return PUBLISHERS.find((one) => one.servers.includes(id));
}

/** The first of each purpose before the second of any, so that the page shows the range. @param {Publisher} publisher */
export function publisherSkills(publisher) {
  /** @type {Map<string, number>} */
  const counts = new Map();
  return CATALOG.filter((skill) => publisherOfSkill(skill) === publisher)
    .map((skill) => {
      const turn = counts.get(skill.category) || 0;
      counts.set(skill.category, turn + 1);
      return { skill, turn };
    })
    .sort((a, b) => a.turn - b.turn)
    .slice(0, MOST_SKILLS)
    .map(({ skill }) => skill);
}

/** @param {Publisher} publisher */
export function publisherServers(publisher) {
  return SERVERS.filter((server) => publisher.servers.includes(server.id));
}

/** The kinds of things on a publisher's page, as translation keys. @param {Publisher} publisher */
export function publisherKinds(publisher) {
  return [
    publisherSkills(publisher).length > 0 && "discover.tab.skills",
    publisher.servers.length > 0 && "discover.tab.servers",
    Object.keys(publisher.plugins).length > 0 && "discover.tab.plugins",
    publisher.kits.length > 0 && "discover.publisher.kits",
  ].filter((key) => typeof key === "string");
}

/** @param {string} kind @param {string} query */
export function filterPublishers(kind, query) {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  return PUBLISHERS.filter((one) => {
    const text = [one.name, one.handle, one.github, one.zh, one.en, ...one.kits.map((kit) => kit.name)].join(" ").toLowerCase();
    return (!kind || one.kind === kind) && words.every((word) => text.includes(word));
  });
}
