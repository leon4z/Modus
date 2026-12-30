// Purpose: Say where each agent looks inside a project, for hooks, and for plugins.
//! The user's own rules, skills and MCP servers come from the tool registry, so this page and the
//! home page agree. Claude Code and Codex have rules this table cannot express and keep their own
//! files. A missing or wrong entry shows wrong results, so check an agent before changing its row.

use super::hooks::Shape;
use super::Section;

/// The project folders a source is looked up in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Folders {
    /// The start folder only.
    Start,
    /// The repository root only.
    Root,
    /// The repository root and the start folder, but nothing between them.
    Ends,
    /// Every folder from the start folder up to the repository root.
    Repository,
    /// Every folder above the start folder, the repository or not.
    Upward,
    /// The closest folder that has the file, inside the repository.
    Nearest,
}

/// How a project earns the right to bring its own content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trust {
    /// Nothing to agree to.
    Open,
    /// The agent asks, but keeps the answer where Modus cannot read it.
    Asks,
    Copilot,
    Grok,
    Pi,
}

/// In each folder the first of these files wins.
pub(super) struct RuleFile {
    pub folders: Folders,
    pub names: &'static [&'static str],
}

pub(super) struct RuleFolder {
    pub folders: Folders,
    pub path: &'static str,
    pub endings: &'static [&'static str],
    pub depth: usize,
}

pub(super) struct ServerFile {
    pub folders: Folders,
    /// The first of these files wins in each folder.
    pub names: &'static [&'static str],
    /// The first of these keys wins, written with dots.
    pub keys: &'static [&'static str],
}

pub(super) enum Place {
    Home,
    Project(Folders),
}

pub(super) struct HookFile {
    pub place: Place,
    /// Every `.json` file inside when it ends with `/`.
    pub path: &'static str,
    /// Written with dots. Empty when the whole file lists hooks.
    pub key: &'static str,
    pub shape: Shape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Plugins {
    /// The agent has none, or keeps them in a form that has not been checked.
    None,
    /// The format Claude Code introduced: an install list plus `enabledPlugins`.
    Listed {
        installed: &'static str,
        settings: &'static str,
    },
    Antigravity,
    Copilot,
    DeepSeek,
    Grok,
    Hermes,
    Kimi,
    Kiro,
    MiniMax,
    OpenClaw,
    OpenCode,
    Pi,
    ZCode,
}

/// Hooks kept as folders with a description and a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HookFolders {
    None,
    Hermes,
    OpenClaw,
}

pub(super) struct Profile {
    pub rules: &'static [RuleFile],
    pub rule_folders: &'static [RuleFolder],
    /// Two rule files with the same text in one folder load once.
    pub drops_equal_rules: bool,
    pub skills: &'static [(Folders, &'static str)],
    /// Skills can ask to be left out of the list the model sees.
    pub manual_skills: bool,
    pub servers: &'static [ServerFile],
    /// `None` when the agent has no hooks.
    pub hooks: Option<&'static [HookFile]>,
    pub hook_folders: HookFolders,
    pub plugins: Plugins,
    pub trust: Trust,
    /// What a project cannot bring before it is trusted.
    pub waits: &'static [Section],
    /// Which copy wins when a project and the user both have the name.
    pub same_skill: SameName,
    pub same_server: SameName,
    /// The files of the user are layers, and the last one with a name wins. Otherwise each belongs to
    /// another client, or all of them count.
    pub servers_in_layers: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SameName {
    /// Both are listed, or the order has not been checked.
    Both,
    ProjectWins,
    UserWins,
}

const NONE: Profile = Profile {
    rules: &[],
    rule_folders: &[],
    drops_equal_rules: false,
    skills: &[],
    manual_skills: false,
    servers: &[],
    hooks: None,
    hook_folders: HookFolders::None,
    plugins: Plugins::None,
    trust: Trust::Open,
    waits: &[Section::Mcp, Section::Hooks],
    same_skill: SameName::Both,
    same_server: SameName::ProjectWins,
    servers_in_layers: false,
};

use Folders::{Ends, Nearest, Repository, Root, Start, Upward};

const fn rule(folders: Folders, names: &'static [&'static str]) -> RuleFile {
    RuleFile { folders, names }
}

const fn below(
    folders: Folders,
    path: &'static str,
    endings: &'static [&'static str],
    depth: usize,
) -> RuleFolder {
    RuleFolder {
        folders,
        path,
        endings,
        depth,
    }
}

const fn servers(folders: Folders, names: &'static [&'static str]) -> ServerFile {
    ServerFile {
        folders,
        names,
        keys: &["mcpServers"],
    }
}

const fn own_hooks(path: &'static str, key: &'static str) -> HookFile {
    HookFile {
        place: Place::Home,
        path,
        key,
        shape: Shape::Events,
    }
}

const fn project_hooks(folders: Folders, path: &'static str, key: &'static str) -> HookFile {
    HookFile {
        place: Place::Project(folders),
        path,
        key,
        shape: Shape::Events,
    }
}

const fn shaped(file: HookFile, shape: Shape) -> HookFile {
    HookFile {
        place: file.place,
        path: file.path,
        key: file.key,
        shape,
    }
}

const MD: &[&str] = &[".md"];
const MD_MDC: &[&str] = &[".md", ".mdc"];

macro_rules! codebuddy {
    ($settings:literal, $installed:literal) => {
        Profile {
            rules: &[rule(Upward, &["CODEBUDDY.md", "AGENTS.md"])],
            rule_folders: &[below(Start, ".codebuddy/rules", MD_MDC, 4)],
            skills: &[(Start, ".codebuddy/skills")],
            manual_skills: true,
            servers: &[servers(Start, &[".mcp.json"])],
            hooks: Some(&[
                own_hooks($settings, "hooks"),
                project_hooks(Start, ".codebuddy/settings.json", "hooks"),
                project_hooks(Start, ".codebuddy/settings.local.json", "hooks"),
            ]),
            plugins: Plugins::Listed {
                installed: $installed,
                settings: $settings,
            },
            trust: Trust::Asks,
            ..NONE
        }
    };
}

macro_rules! qoder {
    ($settings:literal, $installed:literal, $dir:literal) => {
        Profile {
            rules: &[
                rule(Start, &["AGENTS.md"]),
                rule(Start, &["AGENTS.local.md"]),
            ],
            rule_folders: &[below(Start, concat!($dir, "/rules"), MD, 4)],
            skills: &[(Start, concat!($dir, "/skills")), (Start, ".agents/skills")],
            manual_skills: true,
            servers: &[servers(Start, &[".mcp.json"])],
            hooks: Some(&[
                own_hooks($settings, "hooks"),
                project_hooks(Start, concat!($dir, "/settings.json"), "hooks"),
                project_hooks(Start, concat!($dir, "/settings.local.json"), "hooks"),
            ]),
            plugins: Plugins::Listed {
                installed: $installed,
                settings: $settings,
            },
            trust: Trust::Asks,
            ..NONE
        }
    };
}

macro_rules! trae {
    ($hooks:literal) => {
        Profile {
            rules: &[
                rule(Root, &["AGENTS.md"]),
                rule(Root, &["CLAUDE.md"]),
                rule(Root, &["CLAUDE.local.md"]),
            ],
            rule_folders: &[below(Root, ".trae/rules", MD, 3)],
            skills: &[(Root, ".trae/skills")],
            manual_skills: true,
            servers: &[servers(Root, &[".trae/mcp.json"])],
            hooks: Some(&[
                own_hooks($hooks, "hooks"),
                project_hooks(Root, ".trae/hooks.json", "hooks"),
            ]),
            trust: Trust::Asks,
            ..NONE
        }
    };
}

pub(super) fn profile(id: &str) -> Option<&'static Profile> {
    static ANTIGRAVITY: Profile = Profile {
        rules: &[
            rule(Repository, &["AGENTS.md"]),
            rule(Repository, &["GEMINI.md"]),
        ],
        rule_folders: &[below(Repository, ".agents/rules", MD, 0)],
        skills: &[(Repository, ".agents/skills")],
        servers: &[servers(Repository, &[".agents/mcp_config.json"])],
        hooks: Some(&[
            shaped(own_hooks(".gemini/config/hooks.json", ""), Shape::Named),
            shaped(
                project_hooks(Repository, ".agents/hooks.json", ""),
                Shape::Named,
            ),
        ]),
        plugins: Plugins::Antigravity,
        trust: Trust::Asks,
        ..NONE
    };
    static CODEBUDDY: Profile = codebuddy!(
        ".codebuddy/settings.json",
        ".codebuddy/plugins/installed_plugins.json"
    );
    static WORKBUDDY: Profile = codebuddy!(
        ".workbuddy/settings.json",
        ".workbuddy/plugins/installed_plugins.json"
    );
    static WORKBUDDY_AI: Profile = codebuddy!(
        ".workbuddy-ai/settings.json",
        ".workbuddy-ai/plugins/installed_plugins.json"
    );
    static COPILOT: Profile = Profile {
        rules: &[
            rule(Ends, &[".github/copilot-instructions.md"]),
            rule(Ends, &["AGENTS.md"]),
            rule(Ends, &["CLAUDE.md"]),
            rule(Ends, &[".claude/CLAUDE.md"]),
            rule(Ends, &["GEMINI.md"]),
        ],
        rule_folders: &[
            below(Ends, ".github/instructions", &[".instructions.md"], 6),
            below(Ends, ".claude/rules", MD, 6),
        ],
        skills: &[
            (Repository, ".github/skills"),
            (Repository, ".agents/skills"),
            (Repository, ".claude/skills"),
        ],
        manual_skills: true,
        servers: &[servers(Repository, &[".mcp.json"])],
        hooks: Some(&[
            own_hooks(".copilot/hooks/", "hooks"),
            own_hooks(".copilot/settings.json", "hooks"),
            project_hooks(Root, ".github/hooks/", "hooks"),
            project_hooks(Root, ".github/copilot/settings.json", "hooks"),
            project_hooks(Root, ".github/copilot/settings.local.json", "hooks"),
            project_hooks(Root, ".claude/settings.json", "hooks"),
            project_hooks(Root, ".claude/settings.local.json", "hooks"),
        ]),
        plugins: Plugins::Copilot,
        trust: Trust::Copilot,
        same_skill: SameName::ProjectWins,
        ..NONE
    };
    static DEEPSEEK: Profile = Profile {
        rules: &[
            rule(Repository, &["AGENTS.md"]),
            rule(Repository, &["CLAUDE.md"]),
            rule(Repository, &["AGENTS.local.md"]),
            rule(Repository, &["CLAUDE.local.md"]),
        ],
        drops_equal_rules: true,
        skills: &[(Root, ".dsh/skills"), (Root, ".agents/skills")],
        plugins: Plugins::DeepSeek,
        ..NONE
    };
    static GROK: Profile = Profile {
        rules: &[
            rule(Root, &[".cursorrules"]),
            rule(Repository, &["AGENTS.md"]),
            rule(Repository, &["CLAUDE.md"]),
            rule(Repository, &["CLAUDE.local.md"]),
            rule(Repository, &[".claude/CLAUDE.md"]),
        ],
        rule_folders: &[
            below(Repository, ".grok/rules", MD_MDC, 6),
            below(Repository, ".claude/rules", MD_MDC, 6),
            below(Repository, ".cursor/rules", MD_MDC, 6),
        ],
        skills: &[
            (Repository, ".grok/skills"),
            (Repository, ".agents/skills"),
            (Repository, ".claude/skills"),
            (Repository, ".cursor/skills"),
        ],
        manual_skills: true,
        servers: &[
            servers(Repository, &[".mcp.json"]),
            servers(Start, &[".cursor/mcp.json"]),
        ],
        hooks: Some(&[
            own_hooks(".grok/hooks/", "hooks"),
            own_hooks(".claude/settings.json", "hooks"),
            own_hooks(".claude/settings.local.json", "hooks"),
            project_hooks(Ends, ".grok/hooks/", "hooks"),
            project_hooks(Ends, ".claude/settings.json", "hooks"),
            project_hooks(Ends, ".claude/settings.local.json", "hooks"),
        ]),
        plugins: Plugins::Grok,
        trust: Trust::Grok,
        waits: &[
            Section::Rules,
            Section::Skills,
            Section::Mcp,
            Section::Hooks,
            Section::Plugins,
        ],
        ..NONE
    };
    static HERMES: Profile = Profile {
        rules: &[rule(
            Start,
            &[".hermes.md", "AGENTS.md", "CLAUDE.md", ".cursorrules"],
        )],
        hooks: Some(&[]),
        hook_folders: HookFolders::Hermes,
        plugins: Plugins::Hermes,
        ..NONE
    };
    static KIMI: Profile = Profile {
        rules: &[rule(Repository, &["AGENTS.md"])],
        skills: &[(Root, ".agents/skills"), (Root, ".kimi-code/skills")],
        servers: &[
            servers(Root, &[".kimi-code/mcp.json"]),
            servers(Root, &[".mcp.json"]),
        ],
        hooks: Some(&[shaped(
            own_hooks(".kimi-code/config.toml", "hooks"),
            Shape::List,
        )]),
        plugins: Plugins::Kimi,
        trust: Trust::Asks,
        ..NONE
    };
    static KIRO: Profile = Profile {
        rules: &[rule(Root, &["AGENTS.md"])],
        rule_folders: &[below(Root, ".kiro/steering", MD, 6)],
        skills: &[(Root, ".kiro/skills")],
        manual_skills: true,
        servers: &[servers(Root, &[".kiro/settings/mcp.json"])],
        hooks: Some(&[
            shaped(own_hooks(".kiro/hooks/", "hooks"), Shape::List),
            shaped(project_hooks(Root, ".kiro/hooks/", "hooks"), Shape::List),
        ]),
        plugins: Plugins::Kiro,
        trust: Trust::Asks,
        ..NONE
    };
    static MINIMAX: Profile = Profile {
        rules: &[rule(Start, &["CLAUDE.md", "AGENTS.md"])],
        skills: &[
            (Repository, ".minimax/skills"),
            (Repository, ".claude/skills"),
            (Repository, ".agents/skills"),
        ],
        servers: &[servers(Start, &[".mcp.json"])],
        hooks: Some(&[
            own_hooks(".minimax/hooks.json", "hooks"),
            project_hooks(Start, ".minimax/hooks.json", "hooks"),
        ]),
        plugins: Plugins::MiniMax,
        trust: Trust::Asks,
        ..NONE
    };
    static OPENCLAW: Profile = Profile {
        manual_skills: true,
        hooks: Some(&[]),
        hook_folders: HookFolders::OpenClaw,
        plugins: Plugins::OpenClaw,
        ..NONE
    };
    static OPENCODE: Profile = Profile {
        rules: &[rule(Upward, &["AGENTS.md", "CLAUDE.md"])],
        skills: &[
            (Upward, ".agents/skills"),
            (Upward, ".claude/skills"),
            (Upward, ".opencode/skills"),
        ],
        servers: &[
            ServerFile {
                folders: Upward,
                names: &["opencode.jsonc", "opencode.json"],
                keys: &["mcp.servers", "mcp"],
            },
            ServerFile {
                folders: Upward,
                names: &[".opencode/opencode.jsonc", ".opencode/opencode.json"],
                keys: &["mcp.servers", "mcp"],
            },
        ],
        servers_in_layers: true,
        plugins: Plugins::OpenCode,
        ..NONE
    };
    static PI: Profile = Profile {
        rules: &[rule(
            Upward,
            &["AGENTS.override.md", "AGENTS.md", "CLAUDE.md"],
        )],
        skills: &[(Start, ".pi/skills"), (Repository, ".agents/skills")],
        manual_skills: true,
        servers: &[servers(Start, &[".pi/mcp.json"])],
        plugins: Plugins::Pi,
        trust: Trust::Pi,
        waits: &[Section::Skills, Section::Mcp, Section::Plugins],
        ..NONE
    };
    static QODER: Profile = qoder!(
        ".qoder/settings.json",
        ".qoder/plugins/installed_plugins_v2.json",
        ".qoder"
    );
    static QODER_CN: Profile = qoder!(
        ".qoder-cn/settings.json",
        ".qoder-cn/plugins/installed_plugins_v2.json",
        ".qoder-cn"
    );
    static TRAE: Profile = trae!(".trae/hooks.json");
    static TRAE_CN: Profile = trae!(".trae-cn/hooks.json");
    static ZCODE: Profile = Profile {
        rules: &[rule(Nearest, &["AGENTS.md"])],
        skills: &[
            (Repository, ".zcode/skills"),
            (Repository, ".agents/skills"),
        ],
        servers: &[ServerFile {
            folders: Repository,
            names: &[".zcode/config.json", "zcode.json", ".agents/mcp.json"],
            keys: &["mcp.servers", "mcpServers"],
        }],
        hooks: Some(&[
            own_hooks(".zcode/cli/config.json", "hooks.events"),
            project_hooks(Repository, ".zcode/config.json", "hooks.events"),
            project_hooks(Repository, "zcode.json", "hooks.events"),
        ]),
        plugins: Plugins::ZCode,
        trust: Trust::Asks,
        waits: &[Section::Hooks],
        same_skill: SameName::UserWins,
        same_server: SameName::UserWins,
        ..NONE
    };
    Some(match id {
        "antigravity-2" => &ANTIGRAVITY,
        "codebuddy" => &CODEBUDDY,
        "cursor" => &GROK,
        "deepseek-harness" => &DEEPSEEK,
        "github-copilot" => &COPILOT,
        "hermes-agent" => &HERMES,
        "kimi-code" => &KIMI,
        "kiro" => &KIRO,
        "minimax-code" => &MINIMAX,
        "openclaw" => &OPENCLAW,
        "opencode" => &OPENCODE,
        "pi-agent" => &PI,
        "qoder" => &QODER,
        "qoder-cn" => &QODER_CN,
        "trae" => &TRAE,
        "trae-cn" => &TRAE_CN,
        "workbuddy" => &WORKBUDDY,
        "workbuddy-ai" => &WORKBUDDY_AI,
        "zcode" => &ZCODE,
        _ => return None,
    })
}
