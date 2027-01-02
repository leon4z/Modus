// Purpose: Provide deterministic browser data for frontend visual verification.

export const VISUAL_VERIFICATION_VIEWS = [
  "dashboard",
  "agents",
  "rules",
  "skills",
  "mcp",
  "discover",
  "settings",
];

const managedToolIds = ["codex", "claude-code", "dev_tool"];

const fixtureTools = [
  {
    id: "codex",
    name: "Codex",
    detected: true,
    config_dir: "/Users/visual/.codex",
    folders: [{ default_path: "/Users/visual/.codex", path: "/Users/visual/.codex", clients: [], missing: false }],
    skills_dir: "/Users/visual/.codex/skills",
	    capabilities: [
	      {
	        id: "global-rule",
	        kind: "rule",
	        scope: "global",
	        access: "writable",
	        format: "markdown",
	        source_path: "/Users/visual/.codex/AGENTS.md",
	        label: "AGENTS.md",
	        source_confidence: "official_docs",
	      },
	      {
	        id: "project-rule",
	        kind: "rule",
	        scope: "project",
	        access: "readable",
	        format: "markdown",
	        source_path: "/Users/visual/workspace/AGENTS.md",
	        label: "Project AGENTS.md",
	        source_confidence: "official_docs",
	      },
	      {
	        id: "tool-skills",
	        kind: "skill",
	        scope: "tool",
	        access: "writable",
	        format: "skill_directory",
	        source_path: "/Users/visual/.codex/skills",
	        label: "Codex Skills",
	      },
	      {
	        id: "shared-skills",
	        kind: "skill",
	        scope: "shared",
	        access: "read_only",
	        format: "skill_directory",
	        source_path: "/Users/visual/.agents/skills",
	        label: "Shared Skills",
	      },
	      {
	        id: "mcp-config",
	        kind: "mcp",
	        scope: "global",
	        access: "writable",
	        format: "json",
	        source_path: "/Users/visual/.codex/mcp.json",
	        label: "MCP Config",
	      },
	      {
	        id: "settings",
	        kind: "ordinary_config",
	        scope: "global",
	        access: "writable",
	        format: "json",
	        source_path: "/Users/visual/.codex/config.json",
	        label: "Config",
	      },
	    ],
	    rule_sources: [
	      {
	        label: "AGENTS.md",
	        path: "/Users/visual/.codex/AGENTS.md",
	        group: "Global",
	        content: "# Visual global rule\n\nKeep visual checks deterministic.",
	      },
	    ],
	  },
	  {
	    id: "claude-code",
    name: "Claude Code",
    detected: true,
    config_dir: "/Users/visual/.claude",
    folders: [{ default_path: "/Users/visual/.claude", path: "/Users/visual/work/claude", clients: [], missing: true }],
    skills_dir: "/Users/visual/.claude/skills",
	    capabilities: [
	      {
	        id: "global-rule",
	        kind: "rule",
	        scope: "global",
	        access: "writable",
	        format: "markdown",
	        source_path: "/Users/visual/.claude/CLAUDE.md",
	        label: "CLAUDE.md",
	        source_confidence: "official_docs",
	      },
	      {
	        id: "global-rules-directory",
	        kind: "rule",
	        scope: "global",
	        access: "writable",
	        format: "directory",
	        source_path: "/Users/visual/.claude/rules",
	        label: "Rules directory",
	        source_confidence: "official_docs",
	      },
	      {
	        id: "project-rule",
	        kind: "rule",
	        scope: "project",
	        access: "readable",
	        format: "markdown",
	        source_path: "/Users/visual/workspace/CLAUDE.md",
	        label: "Project CLAUDE.md",
	        source_confidence: "official_docs",
	      },
	      {
	        id: "tool-skills",
	        kind: "skill",
	        scope: "tool",
	        access: "writable",
	        format: "skill_directory",
	        source_path: "/Users/visual/.claude/skills",
	        label: "Claude Skills",
	      },
	      {
	        id: "shared-skills",
	        kind: "skill",
	        scope: "shared",
	        access: "read_only",
	        format: "skill_directory",
	        source_path: "/Users/visual/.agents/skills",
	        label: "Shared Skills",
	      },
	      {
	        id: "mcp-support",
	        kind: "mcp",
	        scope: "global",
	        access: "unknown",
	        format: "unknown",
	        source_path: "",
	        label: "MCP",
	      },
	      {
	        id: "settings",
	        kind: "ordinary_config",
	        scope: "global",
	        access: "read_only",
	        format: "json",
	        source_path: "/Users/visual/.claude/settings.json",
	        label: "Settings",
	      },
	    ],
	    rule_sources: [
	      {
	        label: "CLAUDE.md",
	        path: "/Users/visual/.claude/CLAUDE.md",
	        group: "Global",
	        content: "# Visual target rule\n\nTarget file for copy modal evidence.",
	      },
	    ],
	  },
  {
    id: "dev_tool",
    name: "Dev Tool",
    detected: true,
    config_dir: "/Users/visual/.dev-tool",
    skills_dir: "/Users/visual/.dev-tool/skills",
    capabilities: [
      { kind: "rule", scope: "global", access: "unsupported" },
      { kind: "skill", scope: "global", access: "unsupported" },
      { kind: "mcp", scope: "global", access: "unsupported" },
      {
        id: "ordinary-config",
        kind: "ordinary_config",
        scope: "global",
        access: "unknown",
        format: "unknown",
        source_path: "",
        label: "Config",
      },
    ],
  },
];

const toolSelectorManyTools = [
  {
    id: "openclaw",
    name: "OpenClaw",
    detected: true,
    config_dir: "/Users/visual/.openclaw",
    folders: [{ default_path: "/Users/visual/.openclaw", path: "/Users/visual/.openclaw", clients: [], missing: false }],
    skills_dir: "/Users/visual/.openclaw/skills",
    capabilities: [
      {
        id: "trusted-workspace-agents",
        kind: "rule",
        scope: "global",
        access: "writable",
        format: "markdown",
        source_path: "/Users/visual/.openclaw/workspace/AGENTS.md",
        label: "Workspace AGENTS.md",
        source_confidence: "official_docs",
      },
      {
        id: "tool-skills",
        kind: "skill",
        scope: "tool",
        access: "writable",
        format: "skill_directory",
        source_path: "/Users/visual/.openclaw/skills",
        label: "OpenClaw Skills",
      },
      { kind: "mcp", scope: "global", access: "unsupported" },
      {
        id: "openclaw-config",
        kind: "ordinary_config",
        scope: "global",
        access: "writable",
        format: "json",
        source_path: "/Users/visual/.openclaw/openclaw.json",
        label: "OpenClaw Config",
      },
    ],
  },
  {
    id: "cursor",
    name: "Grok Build",
    detected: true,
    config_dir: "/Users/visual/.cursor",
    folders: [{ default_path: "/Users/visual/.cursor", path: "/Users/visual/.cursor", clients: ["APP", "CLI"], missing: false }, { default_path: "/Users/visual/.grok", path: "/Users/visual/.grok", clients: ["CLI"], missing: false }],
    skills_dir: "/Users/visual/.cursor/skills",
    capabilities: [
      {
        id: "cursor-user-rules",
        kind: "rule",
        scope: "global",
        access: "writable",
        format: "mdc",
        source_path: "/Users/visual/.cursor/rules",
        label: "Cursor · rules",
        source_confidence: "certified_local_product_behavior",
      },
      {
        id: "tool-skills",
        kind: "skill",
        scope: "tool",
        access: "writable",
        format: "skill_directory",
        source_path: "/Users/visual/.cursor/skills",
        label: "Cursor Skills",
      },
      {
        id: "shared-skills",
        kind: "skill",
        scope: "shared",
        access: "read_only",
        format: "skill_directory",
        source_path: "/Users/visual/.agents/skills",
        label: "Shared Skills",
      },
      {
        id: "mcp-config",
        kind: "mcp",
        scope: "global",
        access: "writable",
        format: "json",
        source_path: "/Users/visual/.cursor/mcp.json",
        label: "MCP Config",
      },
      {
        id: "ordinary-config",
        kind: "ordinary_config",
        scope: "global",
        access: "unknown",
        format: "unknown",
        source_path: "",
        label: "Config",
      },
    ],
  },
  {
    id: "trae",
    name: "TRAE",
    detected: true,
    config_dir: "/Users/visual/.trae",
    folders: [{ default_path: "/Users/visual/.trae", path: "/Users/visual/.trae", clients: [], missing: false }],
    skills_dir: "",
    capabilities: [
      {
        id: "user-rules",
        kind: "rule",
        scope: "global",
        access: "unsupported",
        format: "unknown",
        source_path: "",
        label: "User Rules",
        source_confidence: "official_community",
        notes: "Trae global rules are not confirmed as a stable external file-backed target for Modus synchronization.",
      },
      {
        id: "project-rules",
        kind: "rule",
        scope: "project",
        access: "read_only",
        format: "markdown",
        source_path: ".trae/rules/project_rules.md",
        label: "Project rules",
        source_confidence: "official_community",
      },
      {
        id: "project-mcp-config",
        kind: "mcp",
        scope: "project",
        access: "read_only",
        format: "json",
        source_path: ".trae/mcp.json",
        label: "Project MCP configuration",
        source_confidence: "official_community",
      },
      {
        id: "skills",
        kind: "skill",
        scope: "tool",
        access: "unknown",
        format: "unknown",
        source_path: "",
        label: "Skills",
        source_confidence: "official_community",
      },
      {
        id: "ordinary-config",
        kind: "ordinary_config",
        scope: "global",
        access: "unknown",
        format: "unknown",
        source_path: "",
        label: "Config",
      },
    ],
  },
];

const toolSelectorManyManagedToolIds = [
  ...managedToolIds,
  ...toolSelectorManyTools.map((tool) => tool.id),
];

const visualRuleBlock = "<!-- MODUS:DEFAULT:START -->\n## Visual baseline rule\n\nKeep workspace rules small and explicit.\n<!-- MODUS:DEFAULT:END -->";
// Cover an appended block, a replaced block, a manual target, and new files.
/** @type {Record<string, any>} */
const injectPreviewFixtures = {
  codex: { expected_block: visualRuleBlock, current_block: visualRuleBlock.replace("small and explicit", "short"), warnings: ["drift"], missing: false },
  "claude-code": { expected_block: visualRuleBlock, missing: false },
  dev_tool: { expected_block: visualRuleBlock, manual: true, missing: true },
  cursor: { expected_block: visualRuleBlock, missing: true },
  trae: { expected_block: visualRuleBlock, missing: true },
};

const defaultRules = [
  {
    id: "common_rule",
    name: "Visual baseline rule",
    content: "# Visual baseline rule\n\nKeep workspace rules small and explicit.\n\nLong editor verification line: keep-this-single-source-line-associated-with-one-gutter-number-even-when-the-editor-wraps-it-across-several-visual-rows-for-cursor-and-selection-review.",
    inject_to: ["codex"],
  },
];
/** @type {null | { common_rule: string, custom_rules: Record<string, string>, custom_rule_pending_targets: Record<string, string[]> }} */
let visualDefaultRuleInjectionBaselines = null;

const skills = [
  {
    name: "visual-review",
    display_name: "Visual Review",
    description: "Review visible frontend changes with deterministic fixture state.",
    path: "/Users/visual/.codex/skills/visual-review",
    tool_statuses: [
      {
        tool_id: "codex",
        tool_name: "Codex",
        status: "installed",
        path: "/Users/visual/.codex/skills/visual-review",
        path_origin: "tool",
        source_variant: null,
        content_relation: "same",
        content_hash: "visual-review-codex",
      },
      {
        tool_id: "claude-code",
        tool_name: "Claude Code",
        status: "installed",
        path: "/Users/visual/.claude/skills/visual-review",
        path_origin: "tool",
        source_variant: null,
        content_relation: "different",
        content_hash: "visual-review-claude",
      },
    ],
  },
  {
    name: "tool-config",
    display_name: "Tool Configuration",
    description: "Inspect registered configuration files.",
    path: "/Users/visual/.claude/skills/tool-config",
    tool_statuses: [
      {
        tool_id: "claude-code",
        status: "installed",
        path: "/Users/visual/.claude/skills/tool-config",
      },
    ],
  },
  {
    name: "gsd",
    display_name: "GSD",
    description: "Coordinate project work with a package of commands and agents.",
    path: "/Users/visual/.codex/skills/gsd",
    tool_statuses: [
      {
        tool_id: "codex",
        status: "installed",
        path: "/Users/visual/.codex/skills/gsd",
      },
    ],
    package: {
      isPackage: true,
      memberCount: 3,
      members: [
        {
          name: "plan-phase",
          displayName: "Plan Phase",
          description: "Create a phase plan.",
          kind: "command",
          relativePath: "commands/plan-phase",
        },
        {
          name: "executor",
          displayName: "Executor",
          description: "Execute planned work.",
          kind: "agent",
          relativePath: "agents/executor",
        },
        {
          name: "checkpoints",
          displayName: "Checkpoints",
          description: "Checkpoint reference.",
          kind: "reference",
          relativePath: "references/checkpoints",
        },
      ],
    },
  },
];

const localToolSkill = {
  name: "local-helper",
  display_name: "Local Helper",
  description: "Local tool directory sources available for direct use.",
  path: "/Users/visual/.codex/skills/local-helper",
  tool_statuses: [
    {
      tool_id: "codex",
      tool_name: "Codex",
      status: "installed",
      path: "/Users/visual/.codex/skills/local-helper",
      content_hash: "visual-local-helper-codex",
      updated_at: "2026-04-30T08:00:00Z",
    },
    {
      tool_id: "claude-code",
      tool_name: "Claude Code",
      status: "installed",
      path: "/Users/visual/.claude/skills/local-helper",
      content_hash: "visual-local-helper-claude",
      updated_at: "2026-04-30T08:03:00Z",
    },
  ],
};

const metadataDriftSkill = {
  name: "metadata-drift",
  display_name: "Metadata Drift",
  description: "Skill metadata exists, but the corresponding content source is missing or inconsistent.",
  path: "/Users/visual/.codex/skills/metadata-drift",
  tool_statuses: [
    {
      tool_id: "codex",
      tool_name: "Codex",
      status: "variant_drifted",
      path: "/Users/visual/.codex/skills/metadata-drift",
      path_origin: "tool",
      content_hash: "visual-metadata-drift",
      updated_at: "2026-05-15T08:00:00Z",
    },
  ],
};

const sharedLinkSkill = {
  name: "shared-design",
  display_name: "Shared Design",
  description: "Shared source used directly by some tools and copied by others.",
  path: "/Users/visual/.agents/skills/shared-design",
  has_variants: [],
  variant_paths: {
    generic: "/Users/visual/.agents/skills/shared-design",
  },
  tool_statuses: [
    {
      tool_id: "codex",
      tool_name: "Codex",
      status: "variant_installed_copy",
      path: "/Users/visual/.agents/skills/shared-design",
      path_origin: "generic",
      content_hash: "visual-shared-design",
      updated_at: "2026-05-04T08:00:00Z",
    },
    {
      tool_id: "claude-code",
      tool_name: "Claude Code",
      status: "notInstalled",
      path: "",
    },
  ],
};

const sharedPickerSkill = {
  ...sharedLinkSkill,
  name: "shared-picker",
  display_name: "Shared Picker",
  path: "/Users/visual/.agents/skills/shared-picker",
  variant_paths: {
    generic: "/Users/visual/.agents/skills/shared-picker",
  },
  tool_statuses: [
    {
      tool_id: "codex",
      tool_name: "Codex",
      status: "variant_installed_copy",
      path: "/Users/visual/.agents/skills/shared-picker",
      path_origin: "generic",
      content_hash: "visual-shared-picker",
      updated_at: "2026-05-04T08:00:00Z",
    },
    {
      tool_id: "claude-code",
      tool_name: "Claude Code",
      status: "variant_installed_copy",
      path: "/Users/visual/.agents/skills/shared-picker",
      path_origin: "generic",
      content_hash: "visual-shared-picker",
      updated_at: "2026-05-04T08:00:00Z",
    },
    {
      tool_id: "openclaw",
      tool_name: "OpenClaw",
      status: "localOnly",
      path: "/Users/visual/.openclaw/skills/shared-picker",
      path_origin: "tool",
      content_hash: "visual-shared-picker-openclaw",
      updated_at: "2026-05-04T08:08:00Z",
    },
    {
      tool_id: "dev_tool",
      tool_name: "Dev Tool",
      status: "notInstalled",
      path: "",
    },
  ],
};

function skillInventoryFixture() {
  const state = getVisualVerificationState();
  const shouldShowUnmanaged = state === "skill-detail-unconnected-connect-action"
    || state === "skill-detail-shared-link"
    || state === "skill-detail-shared-picker";
  const unmanagedSkills = state === "skill-detail-shared-link"
    ? [sharedLinkSkill]
    : state === "skill-detail-shared-picker"
      ? [sharedPickerSkill]
      : [localToolSkill];
  const list = shouldShowUnmanaged
    ? [...unmanagedSkills, ...skills]
    : state === "skill-metadata-drift"
      ? [metadataDriftSkill, ...skills]
    : skills;
  const cloned = clone(list);
  if (showsMembers()) {
    const shared = cloned.find((/** @type {any} */ item) => item.name === "visual-review");
    if (shared) shared.memberStatuses = [
      memberStatus("hermes-agent:coder", "/Users/visual/.hermes/profiles/coder"),
      memberStatus("openclaw:main", "/Users/visual/.openclaw/workspace"),
    ];
  }
  if (state === "skill-detail-content-source-selector") {
    const toolConfig = cloned.find((/** @type {any} */ item) => item.name === "tool-config");
    if (toolConfig) {
      toolConfig.path = "/Users/visual/.claude/skills/tool-config";
      toolConfig.has_variants = ["claude-code", "codex"];
      toolConfig.variant_paths = {
        "claude-code": "/Users/visual/.claude/skills/tool-config",
        codex: "/Users/visual/.codex/skills/tool-config",
      };
      toolConfig.tool_statuses = [
        {
          tool_id: "claude-code",
          tool_name: "Claude Code",
          status: "installed",
          path: "/Users/visual/.claude/skills/tool-config",
        },
        {
          tool_id: "codex",
          tool_name: "Codex",
          status: "installed",
          path: "/Users/visual/.codex/skills/tool-config",
        },
      ];
    }
  }
  return cloned;
}

/** @type {Record<string, { files: Array<{ relative_path: string, is_dir: boolean }>, contents: Record<string, string> }>} */
const skillFilesByPath = {
  "/Users/visual/.agents/skills/shared-design": {
    files: [
      { relative_path: "SKILL.md", is_dir: false },
    ],
    contents: {
      "SKILL.md": "---\nname: shared-design\ndescription: Shared source used by direct readers and copied tools.\n---\n\n# Shared Design\n\nReview shared-source copy management with deterministic fixture state.",
    },
  },
  "/Users/visual/.agents/skills/shared-picker": {
    files: [
      { relative_path: "SKILL.md", is_dir: false },
    ],
    contents: {
      "SKILL.md": "---\nname: shared-picker\ndescription: Shared source picker dedupe fixture.\n---\n\n# Shared Picker\n\nReview source selection when multiple tools consume the same shared path.",
    },
  },
  "/Users/visual/.openclaw/skills/shared-picker": {
    files: [
      { relative_path: "SKILL.md", is_dir: false },
    ],
    contents: {
      "SKILL.md": "---\nname: shared-picker\ndescription: Tool-local alternative for source picker fixture.\n---\n\n# Shared Picker Local\n\nReview source picker alongside a tool-local alternative.",
    },
  },
  "/Users/visual/.codex/skills/visual-review": {
    files: [
      { relative_path: "SKILL.md", is_dir: false },
      { relative_path: "references", is_dir: true },
      { relative_path: "references/checklist.md", is_dir: false },
    ],
    contents: {
      "SKILL.md": "---\nname: visual-review\ndescription: Review visible frontend changes with deterministic fixture state.\n---\n\n# Visual Review\n\nUse this fixture to inspect modal layout, content mode switching, and source selectors.\n\nLong editor verification line: this-single-skill-source-line-should-soft-wrap-without-creating-extra-file-line-numbers-or-moving-the-editing-cursor-away-from-visible-text.",
      "references/checklist.md": "# Checklist\n\n- Header rhythm\n- Capsule treatment\n- Content toolbar spacing",
    },
  },
  "/Users/visual/.claude/skills/visual-review": {
    files: [{ relative_path: "SKILL.md", is_dir: false }],
    contents: {
      "SKILL.md": "---\nname: visual-review\ndescription: Another version, so the sources differ.\n---\n\n# Visual Review\n\nUse this copy to compare sources with different content.",
    },
  },
  "/Users/visual/.claude/skills/tool-config": {
    files: [
      { relative_path: "SKILL.md", is_dir: false },
    ],
    contents: {
      "SKILL.md": "---\nname: tool-config\ndescription: Inspect registered configuration files.\n---\n\n# Tool Configuration\n\nReview configuration surfaces with deterministic fixture state.",
    },
  },
  "/Users/visual/.codex/skills/tool-config": {
    files: [
      { relative_path: "SKILL.md", is_dir: false },
    ],
    contents: {
      "SKILL.md": "---\nname: tool-config\ndescription: Inspect Codex configuration files.\n---\n\n# Tool Configuration\n\nCodex-specific configuration review.",
    },
  },
  "/Users/visual/.codex/skills/gsd": {
    files: [
      { relative_path: "SKILL.md", is_dir: false },
      { relative_path: "commands", is_dir: true },
      { relative_path: "commands/plan-phase", is_dir: true },
      { relative_path: "commands/plan-phase/SKILL.md", is_dir: false },
      { relative_path: "agents", is_dir: true },
      { relative_path: "agents/executor", is_dir: true },
      { relative_path: "agents/executor/SKILL.md", is_dir: false },
      { relative_path: "references", is_dir: true },
      { relative_path: "references/checkpoints", is_dir: true },
      { relative_path: "references/checkpoints/SKILL.md", is_dir: false },
    ],
    contents: {
      "SKILL.md": "---\nname: gsd\ndescription: Coordinate project work with a package of commands and agents.\nversion: 1.4.0\n---\n\n# GSD\n\nPackage root for visual verification.",
      "commands/plan-phase/SKILL.md": "---\nname: plan-phase\n---\n\n# Plan Phase",
      "agents/executor/SKILL.md": "---\nname: executor\n---\n\n# Executor",
      "references/checkpoints/SKILL.md": "---\nname: checkpoints\n---\n\n# Checkpoints",
    },
  },
  "/Users/visual/.codex/skills/local-helper": {
    files: [
      { relative_path: "SKILL.md", is_dir: false },
    ],
    contents: {
      "SKILL.md": "---\nname: local-helper\ndescription: Local helper from Codex.\n---\n\n# Local Helper\n\nCodex-local copy used to verify local source layout.",
    },
  },
  "/Users/visual/.claude/skills/local-helper": {
    files: [
      { relative_path: "SKILL.md", is_dir: false },
    ],
    contents: {
      "SKILL.md": "---\nname: local-helper\ndescription: Local helper from Claude Code.\n---\n\n# Local Helper\n\nClaude-local copy used to verify local source layout.",
    },
  },
};

/** @param {unknown} skillPath */
function getSkillFileFixture(skillPath) {
  return skillFilesByPath[typeof skillPath === "string" ? skillPath : ""] || null;
}

const configFiles = [
  {
    id: "settings",
    label: "Settings",
    path: "/Users/visual/.codex/config.toml",
    format: "toml",
    access: "writable",
    editable: true,
    exists: true,
    size_bytes: 128,
    modified_unix: 1_777_000_000,
  },
  {
    id: "readonly",
    label: "Read Only Settings",
    path: "/Users/visual/.claude/settings.json",
    format: "json",
    access: "read_only",
    editable: false,
    exists: true,
    size_bytes: 64,
    modified_unix: 1_777_000_100,
  },
  {
    id: "unknown",
    label: "Unknown Support",
    path: "/Users/visual/.dev-tool/settings.json",
    format: "json",
    access: "unknown",
    editable: false,
    exists: true,
    size_bytes: 42,
    modified_unix: null,
  },
  {
    id: "unsupported",
    label: "Unsupported Settings",
    path: "/Users/visual/.dev-tool/unsupported.json",
    format: "json",
    access: "unsupported",
    editable: false,
    exists: true,
    size_bytes: 42,
    modified_unix: null,
  },
];

function browserSearchParams() {
  if (typeof window === "undefined") return new URLSearchParams();
  return new URLSearchParams(window.location.search);
}

export function isVisualVerificationMode() {
  const params = browserSearchParams();
  return params.get("visual") === "1" || params.get("visual") === "true";
}

export function getVisualVerificationView() {
  const requested = browserSearchParams().get("view") || "dashboard";
  return VISUAL_VERIFICATION_VIEWS.includes(requested) ? requested : "dashboard";
}

export function getVisualVerificationState() {
  return browserSearchParams().get("state") || "populated";
}

function isFirstRunOnboardingState() {
  return getVisualVerificationState() === "first-run-onboarding";
}

/** Hermes Agent and OpenClaw with members, and a Skill that differs between them. */
function showsMembers() {
  return getVisualVerificationState() === "members";
}

/** @param {string} id @param {string} name @param {string} folder @param {string} ruleFile @param {any} [more] */
function memberTool(id, name, folder, ruleFile, more = {}) {
  const actions = ["view", "read", "edit", "save", "install", "copy", "uninstall", "delete"];
  const rule = `${folder}/${ruleFile}`;
  return {
    id, name, detected: true, config_dir: folder, skills_dir: `${folder}/skills`, folders: [],
    rule_sources: [{ label: ruleFile, path: rule, content: `# ${name}\n\nAnswer in short sentences.\n` }],
    capabilities: [{
      id: "tool-skills", kind: "skill", scope: "tool", access: "writable", format: "skill_directory",
      source_path: `${folder}/skills`, label: `${name} Skills`, action_evidence: actions.map((action) => ({ action, supported: true })),
    }, {
      id: "global-rule", kind: "rule", scope: "global", access: "writable", format: "markdown", source_path: rule, label: ruleFile,
      action_evidence: ["view", "read", "edit", "save", "create", "inject"].map((action) => ({ action, supported: true })),
    }, { id: "mcp-config", kind: "mcp", scope: "global", access: "writable", source_path: `${folder}/config.yaml` }],
    ...more,
  };
}

/** @param {string} agent @param {string} id @param {string} root @param {string} ruleFile @param {any} [more] */
function memberFixture(agent, id, root, ruleFile, more = {}) {
  return {
    address: `${agent}:${id}`, agent, id, name: id, is_default: false, is_agent: false, root, rule_file: `${root}/${ruleFile}`,
    skills_dir: `${root}/skills`, linked: false, own_settings: agent === "hermes-agent", settings_linked: false, ...more,
  };
}

const memberTools = [
  memberTool("hermes-agent", "Hermes Agent", "/Users/visual/.hermes", "SOUL.md", { members: [
    memberFixture("hermes-agent", "default", "/Users/visual/.hermes", "SOUL.md", { address: "hermes-agent", name: "", is_default: true, is_agent: true, tool: null }),
    memberFixture("hermes-agent", "coder", "/Users/visual/.hermes/profiles/coder", "SOUL.md", {
      tool: memberTool("hermes-agent:coder", "Hermes Agent · coder", "/Users/visual/.hermes/profiles/coder", "SOUL.md") }),
    memberFixture("hermes-agent", "researcher", "/Users/visual/.hermes/profiles/researcher", "SOUL.md", {
      tool: memberTool("hermes-agent:researcher", "Hermes Agent · researcher", "/Users/visual/.hermes/profiles/researcher", "SOUL.md") }),
    memberFixture("hermes-agent", "writer", "/Users/visual/.hermes/profiles/writer", "SOUL.md", { linked: true,
      tool: memberTool("hermes-agent:writer", "Hermes Agent · writer", "/Users/visual/.hermes/profiles/writer", "SOUL.md") }),
  ] }),
  memberTool("openclaw", "OpenClaw", "/Users/visual/.openclaw", "workspace/AGENTS.md", {
    rule_sources: ["workspace", "workspace-helper"].map((folder) => ({
      label: `${folder} · AGENTS.md`, path: `/Users/visual/.openclaw/${folder}/AGENTS.md`, content: "# OpenClaw\n\nAnswer in short sentences.\n" })),
    members: [
      memberFixture("openclaw", "main", "/Users/visual/.openclaw/workspace", "AGENTS.md", { is_default: true,
        tool: memberTool("openclaw:main", "OpenClaw · main", "/Users/visual/.openclaw/workspace", "AGENTS.md") }),
      memberFixture("openclaw", "helper", "/Users/visual/.openclaw/workspace-helper", "AGENTS.md", { only_skills: ["weather"],
        tool: memberTool("openclaw:helper", "OpenClaw · helper", "/Users/visual/.openclaw/workspace-helper", "AGENTS.md") }),
    ] }),
];

/** @param {string} id @param {string} folder */
function memberStatus(id, folder) {
  return { toolId: id, toolName: id, status: "installed", path: `${folder}/skills/visual-review`, pathOrigin: "tool", sources: [] };
}

function usesExtendedToolSet() {
  const state = getVisualVerificationState();
  return state === "tool-selector-many"
    || state === "settings-tools"
    || state === "rules-tool-selector-many"
    || state === "inject-confirm"
    || isFirstRunOnboardingState();
}

export function getVisualVerificationToolId() {
  const requested = browserSearchParams().get("tool") || "codex";
  const selectableToolIds = usesExtendedToolSet() ? toolSelectorManyManagedToolIds
    : [...managedToolIds, ...(showsMembers() ? memberTools.map((tool) => tool.id) : [])];
  return selectableToolIds.includes(requested) ? requested : "codex";
}

function pendingVisualState() {
  return new Promise(() => {});
}

/**
 * @param {any} value
 * @returns {any}
 */
function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

/**
 * @param {string} skillName
 * @returns {any}
 */
function packageFixture(skillName) {
  const skill = /** @type {any[]} */ (skillInventoryFixture()).find((item) => item.name === skillName);
  return clone(skill?.package || null);
}

/**
 * @param {any} value
 * @returns {boolean}
 */
function isThenable(value) {
  return Boolean(value && typeof value.then === "function");
}

function dashboardFixture() {
  return {
    detected_count: 3,
    total_skills: 2,
    total_rules: 3,
    tools: fixtureTools.map((tool, index) => ({
      tool_id: tool.id,
      tool_name: tool.name,
      detected: tool.detected,
      rule_count: index === 2 ? 0 : 2,
      skill_count: index === 2 ? 0 : 1,
      mcp_count: index === 0 ? 2 : 0,
      hook_count: index === 0 ? 3 : 0,
      plugin_count: index === 1 ? 4 : 0,
      problems: getVisualVerificationState() !== "home-problems" ? [] : tool.id === "claude-code"
        ? [{ kind: "hooks", key: "hooks:claude-code", toolIds: [tool.id], hooks: [{ events: ["PostToolUse"], matcher: "Edit|Write", command: "node ~/.claude/hooks/format.js", path: "/Users/visual/.claude/settings.json",
          origin: "personal", state: "blocked", reason: "script_missing", missing: "/Users/visual/.claude/hooks/format.js" }] }]
        : index === 0 ? [{ kind: "unreadable_file", key: "file:/Users/visual/.codex/config.toml", toolIds: [tool.id], path: "/Users/visual/.codex/config.toml", view: "config" }] : [],
      config_count: index === 2 ? 0 : 2,
    })),
  };
}

/** @param {string} toolId @param {string | null} project */
function agentContextFixture(toolId, project) {
  const home = "/Users/visual";
  /** @param {string} name @param {string} path @param {string} origin @param {any} [more] */
  const entry = (name, path, origin, more = {}) => ({ name, description: "", path, origin, state: "active", ...more });
  /** @param {string} name @param {string} dir @param {string} origin @param {any} [more] */
  const skill = (name, dir, origin, more = {}) => entry(name, `${dir}/${name}/SKILL.md`, origin, {
    description: `Use when working on ${name.replaceAll("-", " ")} tasks.`, tokens: 120, ...more,
  });
  /** @param {string[]} events @param {string} command @param {any} [more] */
  const hook = (events, command, more = {}) => ({ events, command, path: `${home}/.claude/settings.json`, origin: "personal", state: "active", removable: "entry", ...more });
  const place = memberTools.flatMap((tool) => [tool, ...tool.members.map((/** @type {any} */ member) => member.tool).filter(Boolean)])
    .find((tool) => tool.id === toolId);
  if (place) {
    const openclaw = toolId.startsWith("openclaw");
    return {
      rules: place.rule_sources.slice(0, 1).map((/** @type {any} */ rule) => entry(rule.label, rule.path, "personal", { tokens: 320 })),
      skills: [skill("visual-review", place.skills_dir, "personal"),
        ...(openclaw ? [skill("weather", `${home}/.openclaw/skills`, "personal"),
          skill("pdf", `${home}/.openclaw/skills`, "personal", { state: "blocked", reason: "not_allowed", tokens: undefined })] : [])],
      mcp: [entry("browser-tools", openclaw ? `${home}/.openclaw/openclaw.json` : `${place.config_dir}/config.yaml`, "personal")],
      hooks: openclaw ? [hook(["command:new"], "session-memory", { path: `${home}/.openclaw/hooks/session-memory` })] : [],
      plugins: [{ id: "notes", name: "notes", path: openclaw ? `${home}/.openclaw/extensions/notes` : `${place.config_dir}/plugins/notes`, enabled: true, apps: 0 }],
      unknown: [], skillListFull: false,
    };
  }
  if (toolId === "codex") {
    return {
      rules: [entry("AGENTS.md", `${home}/.codex/AGENTS.md`, "personal", { tokens: 640 }),
        ...(project ? [entry("AGENTS.md", `${project}/AGENTS.md`, "project", { tokens: 7800, reason: "truncated" }),
          entry("AGENTS.md", `${home}/work/AGENTS.md`, "parent", { state: "blocked", reason: "above_repository" })] : [])],
      skills: [skill("shared-design", `${home}/.agents/skills`, "shared", { tokens: 20 }),
        skill("design-to-code", `${home}/.codex/plugins/cache/remote/figma/1/skills`, "plugin", { plugin: "Figma" }),
        skill("skill-creator", `${home}/.codex/skills/.system`, "builtin", { state: "manual", tokens: undefined })],
      mcp: [entry("browser-tools", `${home}/.codex/config.toml`, "personal")],
      hooks: [
        hook(["SessionStart", "UserPromptSubmit", "PreToolUse", "Stop"], ": hook; /bin/sh ~/.orca/hook.sh", { source: "orca", path: `${home}/.codex/hooks.json` }),
        hook(["PreToolUse", "Stop"], "~/Library/Application Support/Muxy/hook.sh stop", { source: "Muxy", path: `${home}/.codex/hooks.json`, state: "blocked", reason: "turned_off" }),
        hook(["SessionStart"], "rex start", { source: "rex", path: `${home}/.codex/hooks.json`, state: "blocked", reason: "needs_approval" })],
      plugins: [{ id: null, name: "Figma", path: `${home}/.codex/plugins/cache/remote/figma/1`, enabled: true, apps: 1 },
        { id: null, name: "GitHub", path: `${home}/.codex/plugins/cache/remote/github/1`, enabled: true, apps: 1 }],
      unknown: [{ section: "mcp", reason: "account_apps" },
        ...(getVisualVerificationState() === "agent-signed-out" ? [{ section: "plugins", reason: "account_plugins", count: 2, names: ["Figma", "GitHub"] }] : [])],
      skillListFull: false,
    };
  }
  return {
    rules: [entry("CLAUDE.md", `${home}/.claude/CLAUDE.md`, "personal", { tokens: 1820 }),
      ...(project ? [entry("AGENTS.md", `${home}/work/AGENTS.md`, "parent", { tokens: 2470 }),
        entry("AGENTS.md", `${project}/AGENTS.md`, "project", { tokens: 2490 }),
        entry("frontend.md", `${project}/.claude/rules/frontend.md`, "project", { state: "conditional" })] : [])],
    skills: [skill("visual-review", `${home}/.claude/skills`, "personal"),
      skill("release-check", `${home}/.claude/skills`, "personal", { state: "manual", tokens: undefined }),
      ...(project ? [skill("site-copy", `${project}/.claude/skills`, "project")] : []),
      ...["workers", "queues", "email"].map((name) => skill(name, `${home}/.claude/plugins/cloud/skills`, "plugin", { plugin: "cloud" })),
      skill("shared-design", `${home}/.agents/skills`, "shared", { state: "blocked", reason: "shared_not_read", tokens: undefined }),
      ...["review", "summarize"].map((name) => skill(name, `${home}/.claude/plugins/code-review/skills`, "plugin", { plugin: "code-review", state: "blocked", reason: "plugin_off", tokens: undefined })),
      entry("old-helper", `${home}/.claude/skills/old-helper`, "personal", { state: "blocked", reason: "broken_link" })],
    mcp: [entry("browser-tools", `${home}/.claude-code/mcp.json`, "personal"),
      entry("cloud", `${home}/.claude/plugins/cloud/.mcp.json`, "plugin", { plugin: "cloud" }),
      ...(project ? [entry("database", `${project}/.mcp.json`, "project", { state: "blocked", reason: "needs_approval" })] : [])],
    hooks: [hook(["PreToolUse"], "~/.claude/hooks/check-command.sh", { matcher: "Bash" }),
      hook(["SessionStart", "SessionEnd", "Stop", "Notification"], "~/.claude/hooks/notify.sh --token •••"),
      hook(["PostToolUse"], "node ~/.claude/hooks/format.js", { source: "format.js", matcher: "Edit|Write", state: "blocked", reason: "script_missing", missing: `${home}/.claude/hooks/format.js` }),
      ...(project ? [hook(["Stop"], "npm run lint", { path: `${project}/.claude/settings.json`, origin: "project", reason: "asks_first" })] : [])],
    plugins: [{ id: "cloud@market", name: "cloud", path: `${home}/.claude/plugins/cloud`, enabled: true, apps: 0 },
      { id: "code-review@market", name: "code-review", path: `${home}/.claude/plugins/code-review`, enabled: false, apps: 0 }],
    unknown: [{ section: "skills", reason: "account_skills", count: 15 }, { section: "mcp", reason: "account_mcp" }],
    skillListFull: getVisualVerificationState() === "agent-list-full",
  };
}

function configFilesFixture() {
  const state = getVisualVerificationState();
  if (state === "loading") return pendingVisualState();
  if (state === "error") throw new Error("Visual fixture configuration error");
  if (state === "empty") return [];
  if (state === "config-single-file") return clone(configFiles.slice(0, 1));
  return clone(configFiles);
}

/**
 * @param {string} toolId
 * @returns {any}
 */
function mcpDiagnosticsFixture(toolId) {
  const state = getVisualVerificationState();
  if (state === "loading") return pendingVisualState();
  if (["missing", "empty", "unreadable", "malformed", "unsupported", "unknown"].includes(state)) {
    return {
      state,
      config_path: `/Users/visual/.${toolId}/mcp.json`,
      servers: [],
    };
  }
  if (state === "error") {
    return {
      state: "error",
      message: "Visual fixture MCP diagnostic error",
      servers: [],
    };
  }
  return {
    state: "loaded",
    config_path: `/Users/visual/.${toolId}/mcp.json`,
    servers: [
      {
        name: "browser-tools",
        description: "Fixture browser automation server",
        server_type: "stdio",
        command: "node",
        enabled: true,
        activation_state: "enabled",
      },
      {
        name: "readonly-docs",
        description: "Fixture documentation server",
        server_type: "http",
        url: "https://docs.example.invalid",
        enabled: false,
        activation_state: "disabled",
      },
    ],
  };
}

/**
 * @param {string} toolId
 * @returns {any}
 */
function mcpConfigSourcesFixture(toolId) {
  const diagnostic = mcpDiagnosticsFixture(toolId);
  if (diagnostic && typeof diagnostic.then === "function") return diagnostic;
  const sourcePath = `/Users/visual/.${toolId}/mcp.json`;
  if (["missing", "unreadable", "malformed", "unsupported", "unknown", "error"].includes(diagnostic.state)) {
    return [{
      id: "mcp-config",
      tool_id: toolId,
      label: "MCP configuration",
      path: diagnostic.state === "unsupported" || diagnostic.state === "unknown" ? null : sourcePath,
      format: "json",
      access: diagnostic.state === "unsupported" ? "unsupported" : diagnostic.state === "unknown" ? "unknown" : "writable",
      source_kind: "file",
      state: diagnostic.state,
      editable: false,
      exists: !["missing", "unsupported", "unknown"].includes(diagnostic.state),
      size_bytes: null,
      modified_unix: null,
      server_count: null,
      message: diagnostic.message || "Visual fixture MCP source state",
      servers: [],
    }];
  }
  return [{
    id: "mcp-config",
    tool_id: toolId,
    label: "MCP configuration",
    path: sourcePath,
    format: "json",
    access: "writable",
    source_kind: "file",
    state: diagnostic.servers?.length ? "loaded" : "empty",
    editable: true,
    exists: true,
    size_bytes: 248,
    modified_unix: 1770000000,
    server_count: diagnostic.servers?.length || 0,
    message: "MCP configuration loaded",
    servers: diagnostic.servers || [],
  }];
}

function managedRulesStateFixture() {
  if (showsMembers()) {
    /** @param {string} id @param {string} name @param {string} path @param {any} [more] */
    const inSync = (id, name, path, more = {}) => ({ tool_id: id, tool_name: name, target_path: `/Users/visual/${path}`, classification: "in_sync", reason: "in_sync", can_write: true, ...more });
    /** @param {string} agent @param {string} name @param {string} path @param {any} [more] */
    const member = (agent, name, path, more = {}) => ({ tool_id: `${agent}:${name}`, agent, name, target_path: `/Users/visual/${path}`, chosen: false, with_agent: false, has_managed_block: false, ...more });
    return {
      summary: { managed_targets: 5, requires_sync_targets: 1, drifted_targets: 0, unresolved_targets: 0, pending_source_rule_sets: 0 },
      targets: [
        inSync("codex", "Codex", ".codex/AGENTS.md"), inSync("claude-code", "Claude Code", ".claude/CLAUDE.md"),
        inSync("hermes-agent", "Hermes Agent", ".hermes/SOUL.md"), inSync("openclaw", "OpenClaw", ".openclaw/workspace/AGENTS.md"),
        inSync("hermes-agent:coder", "Hermes Agent · coder", ".hermes/profiles/coder/SOUL.md", {
          classification: "requires_sync", reason: "missing_managed_block", issue: "change", expected_block: visualRuleBlock, current_block: "" }),
      ],
      members: [
        member("hermes-agent", "coder", ".hermes/profiles/coder/SOUL.md", { chosen: true }),
        member("hermes-agent", "researcher", ".hermes/profiles/researcher/SOUL.md", { has_managed_block: true }),
        member("hermes-agent", "writer", ".hermes/profiles/writer/SOUL.md", { obstacle: "rule_unsafe_path" }),
        member("openclaw", "helper", ".openclaw/workspace-helper/AGENTS.md"),
      ],
    };
  }
  if (getVisualVerificationState() === "rules-tool-override") {
    return {
      summary: { managed_targets: 2, requires_sync_targets: 0, drifted_targets: 0, unresolved_targets: 0, pending_source_rule_sets: 0 },
      targets: [
        { tool_id: "codex", tool_name: "Codex", target_path:"/Users/visual/.codex/AGENTS.override.md", classification:"in_sync", reason:"in_sync", can_write:true },
        { tool_id:"claude-code", tool_name:"Claude Code", target_path:"/Users/visual/.claude/CLAUDE.md", classification:"in_sync", reason:"in_sync", can_write:true },
      ]
    };
  }
  if (getVisualVerificationState() === "rule-missing-file") {
    return {
      summary: {
        managed_targets: 1,
        requires_sync_targets: 1,
        drifted_targets: 0,
        unresolved_targets: 0,
        pending_source_rule_sets: 0,
        affected_tool_ids: ["codex"],
      },
      rule_sets: [
        {
          rule_id: "common_rule",
          rule_name: "Visual baseline rule",
          managed_tool_ids: ["codex"],
          source_pending: false,
        },
      ],
      targets: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          target_path: "/Users/visual/.codex/AGENTS.md",
          rule_set_ids: ["common_rule"],
          rule_set_names: ["Visual baseline rule"],
          classification: "requires_sync",
          issue: "create",
          reason: "file_missing",
          can_read: true,
          can_write: true,
          source_pending: false,
          has_managed_block: false,
          expected_block: "<!-- MODUS:DEFAULT:START -->\n## Visual baseline rule\n\n# Visual baseline rule\n\nKeep workspace rules small and explicit.\n<!-- MODUS:DEFAULT:END -->",
          current_block: "",
          message: "Rule target file will be created during injection",
        },
      ],
    };
  }
  if (getVisualVerificationState() === "rule-issue") {
    return {
      summary: {
        managed_targets: 1,
        requires_sync_targets: 0,
        drifted_targets: 1,
        unresolved_targets: 0,
        pending_source_rule_sets: 1,
        affected_tool_ids: ["codex"],
      },
      rule_sets: [
        {
          rule_id: "common_rule",
          rule_name: "Visual baseline rule",
          managed_tool_ids: ["codex"],
          source_pending: true,
        },
      ],
      targets: [
        {
          tool_id: "codex",
          tool_name: "Codex",
          target_path: "/Users/visual/.codex/AGENTS.md",
          rule_set_ids: ["common_rule"],
          rule_set_names: ["Visual baseline rule"],
          classification: "drifted",
          issue: "change",
          reason: "pending_source",
          can_read: true,
          can_write: true,
          source_pending: true,
          has_managed_block: true,
          expected_block: "<!-- MODUS:DEFAULT:START -->\n## Visual baseline rule\n\n# Visual baseline rule\n\nKeep workspace rules small and explicit.\n<!-- MODUS:DEFAULT:END -->",
          current_block: "<!-- MODUS:DEFAULT:START -->\n## Visual baseline rule\n\n# Visual baseline rule\n\nKeep the older tool-local copy for comparison.\n<!-- MODUS:DEFAULT:END -->",
        },
      ],
    };
  }
  return {
    summary: {
      managed_targets: 1,
      requires_sync_targets: 0,
      drifted_targets: 0,
      unresolved_targets: 0,
      pending_source_rule_sets: 0,
    },
    targets: [],
  };
}

/**
 * @param {{
 *   action?: string,
 *   changeKind?: string,
 *   entryKind?: string,
 *   skillName?: string,
 *   toolId?: string,
 *   path?: string,
 * }} args
 */
function operationPreviewFixture({
  action = "delete",
  changeKind = action,
  entryKind = action === "create" ? "file" : "",
  skillName = "visual-review",
  toolId = "codex",
  path = "/Users/visual/.codex/skills/visual-review",
} = {}) {
  return {
    changes: [
      {
        action,
        changeKind,
        entryKind,
        skillName,
        subject: toolId,
        toolName: toolId === "claude-code" ? "Claude Code" : toolId === "dev_tool" ? "Dev Tool" : "Codex",
        path,
      },
    ],
    creates: action === "create" ? [path] : [],
    deletes: action === "delete" ? [path] : [],
    overwrites: action === "overwrite" ? [path] : [],
    preserves: [],
    message: "Visual verification preview only.",
  };
}

/** @type {Record<string, (args?: any) => any>} */
const commandFixtures = {
  list_tools: () => {
    const state = getVisualVerificationState();
    const tools = clone(fixtureTools);
    if (usesExtendedToolSet()) {
      tools.push(...clone(toolSelectorManyTools));
    }
    if (showsMembers()) tools.push(...clone(memberTools));
    if (state === "rules-tool-override") {
      const codex = tools.find((/** @type {any} */ tool) => tool.id === "codex");
      const primary = codex?.capabilities?.find((/** @type {any} */ c) => c.id === "global-rule");
      if (primary) primary.source_path = "/Users/visual/.codex/AGENTS.override.md";
      codex?.rule_sources?.push({ label: "AGENTS.override.md", path: "/Users/visual/.codex/AGENTS.override.md",
        group: "Global", content: "# Local overrides\n\nApply team conventions." });
    }
    if (state === "rules-tool-multiple") {
      const codex = tools.find((/** @type {any} */ tool) => tool.id === "codex");
      if (codex) {
        codex.rule_sources = [
          ...(codex.rule_sources || []),
          {
            label: "TEAM.md",
            path: "/Users/visual/.codex/TEAM.md",
            group: "Global",
            content: "# Team rule\n\nUse this second file to review collection detail navigation.",
          },
        ];
      }
    }
    if (state === "rules-tool-directory") {
      const codex = tools.find((/** @type {any} */ tool) => tool.id === "codex");
      if (codex) {
        codex.rule_sources = [
          {
            label: "AGENTS.md",
            path: "/Users/visual/.codex/workspace/AGENTS.md",
            group: "workspace",
            content: "# Workspace Rule\n\nDefault workspace guidance for directory visual evidence.",
          },
          {
            label: "TEAM.md",
            path: "/Users/visual/.codex/workspace/team/TEAM.md",
            group: "workspace/team",
            content: "# Team Rule\n\nNested team guidance for directory visual evidence.",
          },
          {
            label: "LOCAL.md",
            path: "/Users/visual/.codex/local/LOCAL.md",
            group: "local",
            content: "# Local Rule\n\nSecond root for tree navigation evidence.",
          },
        ];
      }
    }
    if (state === "skill-detail-shared-link" || state === "skill-detail-shared-picker") {
      const claude = tools.find((/** @type {any} */ tool) => tool.id === "claude-code");
      if (claude) {
        claude.allow_external_generic_symlink = true;
        claude.capabilities = (claude.capabilities || []).map((/** @type {any} */ cap) => cap.kind === "skill"
          ? { ...cap, access: "writable" }
          : cap);
      }
      const devTool = tools.find((/** @type {any} */ tool) => tool.id === "dev_tool");
      if (devTool) {
        devTool.allow_external_generic_symlink = true;
        devTool.capabilities = (devTool.capabilities || []).map((/** @type {any} */ cap) => cap.kind === "skill"
          ? { ...cap, access: "writable" }
          : cap);
      }
      if (state === "skill-detail-shared-picker") {
        tools.push({
          id: "openclaw",
          name: "OpenClaw",
          detected: true,
          config_dir: "/Users/visual/.openclaw",
          skills_dir: "/Users/visual/.openclaw/skills",
          capabilities: [
            { kind: "skill", scope: "global", access: "writable" },
          ],
        });
      }
    }
    return tools;
  },
  is_initialized: () => !isFirstRunOnboardingState(),
  get_language: () => browserSearchParams().get("lang") || "en",
  get_ui_scale: () => "standard",
  set_ui_scale: () => null,
  get_command_line: () => ({ available: true, name: "modus", path: "/opt/homebrew/bin/modus", found: true, skill: true }),
  install_command_line: () => ({ state: { available: true, name: "modus", path: "/opt/homebrew/bin/modus", found: true, skill: true }, not_linked: [] }),
  uninstall_command_line: () => ({ available: true, name: "modus", path: null, found: false, skill: false }),
  get_usage_count_enabled: () => true,
  set_usage_count_enabled: () => null,
  send_usage_count: () => null,
  get_damaged_config_copy: () => null,
  open_in_text_editor: () => null,
  get_theme: () => isFirstRunOnboardingState() || browserSearchParams().get("theme") === "dark" ? "dark" : "light",
  get_managed_tools: () => isFirstRunOnboardingState()
    ? []
    : usesExtendedToolSet()
    ? clone(toolSelectorManyManagedToolIds)
    : [...managedToolIds, ...(showsMembers() ? memberTools.map((tool) => tool.id) : [])],
  set_managed_tools: () => true,
  get_handled_new_tool_ids: () => [],
  set_handled_new_tool_ids: () => true,
  list_agent_projects: () => [
    "/Users/visual/Documents/voice-notes",
    "/Users/visual/Library/Mobile Documents/com~apple~CloudDocs/reading-list",
    "/Users/visual/labs/weather",
    "/Users/visual/work/clients/mobile-app",
    "/Users/visual/work/site",
  ],
  read_agent_item: ({ item = {} } = {}) => ({
    content: item.kind === "rules" ? "# Project rules\n\nRun the tests before you commit.\n" : JSON.stringify({ command: "npx", args: ["-y", "@example/server"], env: { API_KEY: "demo-key" } }, null, 2),
    revision: item.plugin ? null : "rev",
  }),
  save_agent_item: ({ content = "" } = {}) => ({ content, revision: "rev-2" }),
  read_agent_hook: () => JSON.stringify({ SessionStart: [{ hooks: [{ type: "command", command: "~/.claude/hooks/notify.sh --token demo-token" }] }] }, null, 2),
  remove_agent_hook: () => "/Users/visual/.modus/backups/hooks/claude-code/config_20260101_120000_demo.json",
  get_agent_context: ({ toolId, project } = {}) => agentContextFixture(toolId, project),
  discover_search: () => [
    { repo: "anthropics/skills", skill: "pdf", name: "pdf", installs: 257305, taken: true },
    { repo: "anthropics/skills", skill: "docx", name: "docx", installs: 244904, taken: false },
    { repo: "openai/skills", skill: "pdf", name: "pdf", installs: 18204, taken: true },
  ],
  discover_open: ({ address = "" } = {}) => ({
    id: 1, repo: "anthropics/skills", branch: "HEAD", picked: /skills\.sh|\/tree\//.test(address) ? "skills/pdf" : null, cached: false,
    skills: [
      { folder: "skills/canvas-design", name: "canvas-design", description: "Create posters and other static designs as PNG and PDF.", copy: "none" },
      { folder: "skills/docx", name: "docx", description: "Create, read and edit Word documents.", copy: "same" },
      { folder: "skills/pdf", name: "pdf", description: "Read, merge, split and fill PDF files.", copy: "different" },
    ],
  }),
  discover_refresh: () => false,
  discover_cancel: () => null,
  discover_skill: () => ({
    files: [
      { path: "LICENSE.txt", script: false }, { path: "SKILL.md", script: false }, { path: "forms.md", script: false },
      { path: "scripts/fill_form.py", script: true }, { path: "scripts/split.py", script: true },
    ],
    skipped: [], runs_commands: false, shared_readers: ["codex"],
    places: [
      { id: "generic", root: "/Users/visual/.agents/skills", existing: [] },
      { id: "claude-code", root: "/Users/visual/.claude/skills", existing: [{ path: "/Users/visual/.claude/skills/pdf", copy: "different" }] },
      { id: "codex", root: "/Users/visual/.codex/skills", existing: [] },
      ...(showsMembers() ? memberTools.flatMap((tool) => [tool, ...tool.members.filter((/** @type {any} */ member) => member.tool && !member.linked).map((/** @type {any} */ member) => member.tool)])
        .map((/** @type {any} */ tool) => ({ id: tool.id, root: tool.skills_dir, existing: [] })) : []),
    ],
  }),
  discover_read: ({ file } = {}) => file === "SKILL.md"
    ? "---\nname: pdf\ndescription: Read, merge, split and fill PDF files.\n---\n\n# PDF\n\nUse the scripts in `scripts/` to work with PDF files.\n\n## Fill a form\n\n1. List the fields.\n2. Write the values.\n3. Check the result.\n"
    : "Sample\n",
  discover_add: ({ targets = [] } = {}) => targets.map((/** @type {any} */ target) => ({ id: target.id, path: `${target.root}/pdf`, error: null })),
  discover_servers: () => [
    {
      id: "io.github.netdata/mcp-server", title: "Netdata", description: "Real-time infrastructure monitoring with metrics, logs and alerts.", repo: "netdata/netdata", homepage: "https://www.netdata.cloud",
      ways: [{
        transport: "http", url: "https://app.netdata.cloud/api/v1/mcp", command: "", args: [], headers: {}, env: {},
        inputs: [{ place: "header", name: "Authorization", description: "Netdata Cloud API token", secret: true, required: true, before: "Bearer ", after: "" }],
      }],
    },
    { id: "coplaydev/unity-mcp", title: "Unity", description: "Control the Unity Editor.", repo: "CoplayDev/unity-mcp", homepage: "", ways: [] },
  ],
  mcp_program_found: () => true,
  mcp_add_places: () => [
    { tool_id: "claude-code", source_id: "mcp-config", label: "MCP", path: "/Users/visual/.claude.json", problem: null, twin: null },
    { tool_id: "codex", source_id: "mcp-config", label: "MCP", path: "/Users/visual/.codex/config.toml", problem: null, twin: "docs" },
    { tool_id: "openclaw", source_id: "mcp-config", label: "MCP", path: "/Users/visual/.openclaw/openclaw.json", problem: "exists", twin: null },
    ...(showsMembers() ? ["hermes-agent", "hermes-agent:coder", "hermes-agent:researcher"].map((tool_id) => ({
      tool_id, source_id: "mcp-config", label: "MCP", path: `/Users/visual/.hermes/${tool_id.includes(":") ? `profiles/${tool_id.split(":")[1]}/` : ""}config.yaml`, problem: null, twin: null })) : []),
  ],
  mcp_add_preview: ({ server, targets = [] } = {}) => targets.map((/** @type {any} */ target) => ({
    ...target, creates: false, path: target.tool_id === "codex" ? "/Users/visual/.codex/config.toml" : "/Users/visual/.claude.json",
    content: target.tool_id === "codex"
      ? `[mcp_servers.${server.name}]\nurl = "${server.url}"\n`
      : JSON.stringify({ type: server.transport, url: server.url }, null, 2),
  })),
  mcp_add: ({ targets = [] } = {}) => targets.map((/** @type {any} */ target) => target.tool_id === "codex"
    ? { ...target, path: null, error: "configuration_changed" }
    : { ...target, path: "/Users/visual/.claude.json", error: null }),
  mcp_remove: () => "/Users/visual/.modus/backups/mcp/claude.json",
  discover_plugins: ({ agent } = {}) => ({
    program: true, read_only: agent === "codex",
    plugins: (agent === "codex" ? [
      { name: "figma", title: "Figma", description: "Turn designs into code.", category: "Creativity", author: "Figma", homepage: "https://www.figma.com", state: "account" },
      { name: "game-studio", title: "Game Studio", description: "Build small games for the web.", category: "Developer Tools", author: "OpenAI", homepage: "", state: "no" },
    ] : [
      { name: "feature-dev", title: "feature-dev", description: "Develop features step by step, from exploring the code to reviewing the result.", category: "development", author: "Anthropic", homepage: "https://github.com/anthropics/claude-plugins-official", state: "no" },
      { name: "stripe", title: "stripe", description: "Stripe development plugin for Claude.", category: "development", author: "Stripe", homepage: "https://stripe.com", state: "yes" },
      { name: "security-guidance", title: "security-guidance", description: "Warns about possible security problems while files are edited.", category: "security", author: "Anthropic", homepage: "", state: "no" },
    ]).map((plugin) => ({ title_zh: "", description_zh: "", ...plugin, id: `${plugin.name}@${agent === "codex" ? "openai-curated" : "claude-plugins-official"}` })),
  }),
  discover_plugin_targets: ({ agent } = {}) => [
    { agent, state: "no", problem: null },
    ...(agent === "claude-code" ? [{ agent: "zcode", state: "no", problem: null }, { agent: "cursor", state: "yes", problem: null }] : []),
  ],
  discover_plugin_parts: ({ id = "" } = {}) => {
    const name = id.split("@")[0];
    const part = (/** @type {string} */ own, folder = "agents", files = [`${own}.md`]) => ({ name: own, folder, files, config: "" });
    const dev = name === "feature-dev";
    return {
      skills: dev ? [] : [part(name, `skills/${name}`, ["SKILL.md", "references/api.md"])], commands: dev ? [part("feature-dev", "commands")] : [],
      agents: dev ? ["code-architect", "code-explorer", "code-reviewer"].map((own) => part(own)) : [],
      mcp: name === "stripe" ? [{ name: "stripe", folder: "", files: [], config: JSON.stringify({ type: "http", url: "https://mcp.stripe.com" }, null, 2) }] : [],
      lsp: [], rules: [], hooks: name === "security-guidance", apps: false,
    };
  },
  discover_plugin_read: ({ file } = {}) => `# ${file}\n\nRead the request, then plan the change.\n`,
  discover_plugin_command: ({ agent, id, add } = {}) => (/** @type {Record<string, string>} */ ({
    zcode: `zcode plugins ${add ? "install" : "uninstall"} ${id}${add ? "" : " --force"}`,
    cursor: `grok plugin ${add ? "install" : "uninstall"} ${id}`,
  }))[agent] || `claude plugin ${add ? "install" : "uninstall"} ${id}${add ? "" : " --keep-data"}`,
  discover_cli_command: () => "brew install --cask kiro-cli",
  discover_cli_install: () => ({ ok: true, output: "" }),
  discover_plugin_change: ({ agent, add } = {}) => (add && agent === "zcode" ? { ok: false, output: "Error: could not reach github.com", state: "no" } : { ok: true, output: "", state: add ? "yes" : "no" }),
	  get_dashboard: () => dashboardFixture(),
	  list_default_rules: () => clone(defaultRules),
	  save_default_rule: () => true,
  preview_rule_change: ({ toolId, path } = {}) => ({
    path, tools: [toolId], warnings: [], revision: "sample", identity: "sample-file",
    ...(getVisualVerificationState() === "inject-confirm" ? injectPreviewFixtures[toolId] : {}),
  }),
	  inject_default_rules: () => true,
	  copy_rule: () => true,
	  read_rule_content: ({ path } = {}) => {
	    const sources = commandFixtures.list_tools().flatMap((/** @type {any} */ tool) => [tool, ...(tool.members || []).map((/** @type {any} */ member) => member.tool)])
	      .flatMap((/** @type {any} */ tool) => tool?.rule_sources || []);
	    return { identity: "sample-file", content: sources.find((/** @type {any} */ source) => source.path === path)?.content || "# Visual rule\n" };
	  },
	  get_default_rule_injection_baselines: () => {
	    if (getVisualVerificationState() === "rule-issue") {
	      return {
	        common_rule: "old-visual-baseline",
	        custom_rules: {},
	        custom_rule_pending_targets: {},
	      };
	    }
	    return clone(visualDefaultRuleInjectionBaselines || {
	      common_rule: "",
	      custom_rules: {},
	      custom_rule_pending_targets: {},
	    });
	  },
  set_default_rule_injection_baselines: ({ baselines } = {}) => {
    visualDefaultRuleInjectionBaselines = clone(baselines || {
      common_rule: "",
      custom_rules: {},
      custom_rule_pending_targets: {},
    });
    return true;
  },
  get_managed_rules_state: () => managedRulesStateFixture(),
  diff_rules: ({ leftContent = "", leftLabel = "Left", rightContent = "", rightLabel = "Right" } = {}) => ({
    left_label: leftLabel,
    right_label: rightLabel,
    changes: !leftContent ? rightContent.split("\n").map((/** @type {string} */ content) => ({ tag: "insert", content })) : [
      { tag: "equal", content: "<!-- MODUS:DEFAULT:START -->" },
      { tag: "delete", content: leftContent.split("\n").find((/** @type {string} */ line) => line.startsWith("Keep ")) || leftContent },
      { tag: "insert", content: rightContent.split("\n").find((/** @type {string} */ line) => line.startsWith("Keep ")) || rightContent },
      { tag: "equal", content: "<!-- MODUS:DEFAULT:END -->" },
    ],
  }),
  write_application_log: () => true,
  scan_skill_inventory: () => ({ skills: skillInventoryFixture() }),
  scan_skill_inventory_entry: ({ skillName } = {}) => {
    const skills = skillInventoryFixture();
    return clone(skills.find((/** @type {any} */ skill) => skill.name === skillName) || skills[0]);
  },
  list_generic_skills: () => skillInventoryFixture().slice(0, 1),
  list_skills: () => skillInventoryFixture(),
  list_skill_files: ({ skillPath } = {}) => clone(getSkillFileFixture(skillPath)?.files || []),
  read_skill_content: ({ skillPath } = {}) => ({
    skill_md_content: getSkillFileFixture(skillPath)?.contents["SKILL.md"] || "",
  }),
  read_skill_file: ({ skillPath, relativePath } = {}) => {
    const fixture = getSkillFileFixture(skillPath);
    const key = typeof relativePath === "string" ? relativePath : "SKILL.md";
    return fixture?.contents[key] || "";
  },
  write_skill_file: () => true,
  get_mcp_diagnostics: ({ toolId } = {}) => mcpDiagnosticsFixture(toolId || getVisualVerificationToolId()),
  list_mcp_config_sources: ({ toolId } = {}) => mcpConfigSourcesFixture(toolId || getVisualVerificationToolId()),
  read_mcp_server_config_fragment: ({ toolId, sourceId, serverName } = {}) => {
    const targetToolId = toolId || getVisualVerificationToolId();
    const source = mcpConfigSourcesFixture(targetToolId)[0];
    const server = (source.servers || [])[0] || { name: serverName || "browser-tools", server_type: "stdio" };
    return {
      tool_id: targetToolId,
      source_id: sourceId || source.id,
      server_name: serverName || server.name,
      label: serverName || server.name,
      path: source.path,
      format: source.format,
      editable: source.editable,
      revision: "visual-1",
      content: "{\n  \"command\": \"node\",\n  \"args\": [\"server.js\"],\n  \"env\": {\n    \"BROWSER_TOKEN\": \"visual-secret\"\n  }\n}\n",
      server,
    };
  },
  save_mcp_server_config_fragment: () => ({
    backup_path: "/Users/visual/.modus/backups/mcp-config/codex/mcp-config/mcp.json",
    size_bytes: 256,
    modified_unix: 1770000100,
    servers: [],
  }),
  list_mcp_servers: ({ toolId } = {}) => {
    const diagnostic = mcpDiagnosticsFixture(toolId || getVisualVerificationToolId());
    if (diagnostic && typeof diagnostic.then === "function") return diagnostic;
    return diagnostic.servers || [];
  },
  set_unsaved_changes: () => null,
  list_config_files: () => configFilesFixture(),
  read_config_file: ({ fileId } = {}) => {
    const file = configFiles.find((item) => item.id === fileId) || configFiles[0];
    return {
      ...clone(file),
      revision: "visual",
      content: file.format === "toml"
        ? "model = \"gpt-5\"\n[plugins.\"build-web-apps@openai-curated-with-an-extra-long-name-for-visual-wrap-check\"]\nenabled = true\n[profiles.community]\ntrust_level = \"trusted\"\n"
        : "{\n  \"model\": \"gpt-5\"\n}\n",
    };
  },
  save_config_file: () => ({
    revision: "visual",
    backup_path: "/Users/visual/.backup/config",
    size_bytes: 160,
    modified_unix: 1_777_000_200,
  }),
  get_injection_targets: () => ({
    codex: "/Users/visual/.codex/AGENTS.md",
    "claude-code": "/Users/visual/.claude/CLAUDE.md",
    ...(getVisualVerificationState() === "inject-confirm" ? {
      "claude-code": "/Users/visual/.claude/workspaces/user-0123456789abcdef-personal/shared-team-rules/CLAUDE.md",
      dev_tool: "/Users/visual/.dev-tool/AGENTS.md",
      cursor: "/Users/visual/.cursor/rules/AGENTS.mdc",
      trae: "/Users/visual/.trae/user_rules/AGENTS.md",
    } : {}),
  }),
  set_tool_folder: () => ({ rules: 1, skills: 6, servers: 2, configs: 2 }),
  find_folder_sources: ({ folder } = {}) => ({
    rule_directory: "", global_rule_file: `${folder}/AGENTS.md`, skills_dir: `${folder}/skills`, mcp_config: "", tool_config: `${folder}/settings.json`,
  }),
  get_custom_tools: () => [],
  install_skill_v2: (args = {}) => args.dryRun === false
    ? true
    : operationPreviewFixture({
      action: "create",
      entryKind: "symlink",
      skillName: args.skillName || "visual-review",
      toolId: args.toolId || "codex",
      path: `/Users/visual/.${args.toolId || "codex"}/skills/${args.skillName || "visual-review"}`,
    }),
  copy_skill_to_tool: (args = {}) => args.dryRun === false
    ? true
    : operationPreviewFixture({
      action: "copy",
      changeKind: "create",
      entryKind: "file",
      skillName: args.skillName || "shared-design",
      toolId: args.toolId || "claude-code",
      path: `/Users/visual/.${args.toolId || "claude-code"}/skills/${args.skillName || "shared-design"}`,
    }),
  link_shared_skill_to_tool: (args = {}) => args.dryRun === false
    ? true
    : operationPreviewFixture({
      action: "install",
      changeKind: "create",
      entryKind: "symlink",
      skillName: args.skillName || "shared-design",
      toolId: args.toolId || "claude-code",
      path: `/Users/visual/.${args.toolId || "claude-code"}/skills/${args.skillName || "shared-design"}`,
    }),
  uninstall_skill_v2: (args = {}) => args.dryRun === false
    ? true
    : operationPreviewFixture({
        action: "delete",
        skillName: args.skillName || "visual-review",
        toolId: args.toolId || "codex",
        path: `/Users/visual/.${args.toolId || "codex"}/skills/${args.skillName || "visual-review"}`,
      }),
  delete_skill_from_tool_v2: (args = {}) => args.dryRun === false
    ? true
    : operationPreviewFixture({
      action: "delete",
      skillName: args.skillName || "visual-review",
      toolId: args.toolId || "codex",
      path: `/Users/visual/.${args.toolId || "codex"}/skills/${args.skillName || "visual-review"}`,
    }),
  delete_skill_v2: (args = {}) => args.dryRun === false
    ? true
    : operationPreviewFixture({
      action: "delete",
      skillName: args.skillName || "visual-review",
      toolId: "codex",
      path: `/Users/visual/.codex/skills/${args.skillName || "visual-review"}`,
    }),
  get_application_log_path: () => "/Users/visual/Library/Application Support/Modus/logs/app.log",
};

/**
 * @param {string} command
 * @param {Record<string, any>} [args]
 */
export async function getVisualInvokeResponse(command, args = {}) {
  const handler = commandFixtures[command];
  if (!handler) {
    throw new Error(`No visual verification fixture registered for command: ${command}`);
  }
  return handler(args || {});
}

/**
 * @param {string} view
 * @param {{ state?: string, tool?: string }} [options]
 */
export function getVisualVerificationUrl(view, options = {}) {
  const params = new URLSearchParams({
    visual: "1",
    view: VISUAL_VERIFICATION_VIEWS.includes(view) ? view : "dashboard",
  });
  if (options.state) params.set("state", options.state);
  if (options.tool) params.set("tool", options.tool);
  return `/?${params.toString()}`;
}
