// Purpose: Shared skill and configuration data shapes exposed by tool adapters.

use crate::platform::tool_catalog::availability::ProtectedSources;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SkillPackageMember {
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub kind: String,
    pub relative_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SkillPackageInfo {
    pub is_package: bool,
    pub member_count: usize,
    pub members: Vec<SkillPackageMember>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillInfo {
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub path: String,
    pub tool_id: String,
    pub has_scripts: bool,
    #[serde(default)]
    pub broken_symlink: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<SkillPackageInfo>,
    pub files: Vec<String>,
    pub skill_md_content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigEntry {
    pub key: String,
    pub value: String,
    pub source_path: String,
    pub editable: bool,
    pub category: String,
}

/// Read the display name and description from the YAML header of SKILL.md.
/// Only top-level fields count. Nested fields can use the same names.
pub fn parse_skill_frontmatter(content: &str) -> (String, String) {
    read_skill_frontmatter(content.as_bytes())
}

/// The only fields read from a header. The rest is skipped without building it in memory, because
/// a small header can repeat one long value until it takes gigabytes.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Frontmatter {
    name: PlainText,
    description: PlainText,
    hooks: Option<serde::de::IgnoredAny>,
}

/// The text of a field, or `None` when it holds anything else.
#[derive(Default)]
struct PlainText(Option<String>);

impl<'de> Deserialize<'de> for PlainText {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::{Error, IgnoredAny, MapAccess, SeqAccess, Visitor};
        struct Text;
        impl<'de> Visitor<'de> for Text {
            type Value = PlainText;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a value")
            }
            fn visit_str<E: Error>(self, text: &str) -> Result<PlainText, E> {
                Ok(PlainText(Some(text.into())))
            }
            fn visit_bool<E: Error>(self, _: bool) -> Result<PlainText, E> {
                Ok(PlainText(None))
            }
            fn visit_i64<E: Error>(self, _: i64) -> Result<PlainText, E> {
                Ok(PlainText(None))
            }
            fn visit_u64<E: Error>(self, _: u64) -> Result<PlainText, E> {
                Ok(PlainText(None))
            }
            fn visit_f64<E: Error>(self, _: f64) -> Result<PlainText, E> {
                Ok(PlainText(None))
            }
            fn visit_unit<E: Error>(self) -> Result<PlainText, E> {
                Ok(PlainText(None))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<PlainText, A::Error> {
                while items.next_element::<IgnoredAny>()?.is_some() {}
                Ok(PlainText(None))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut items: A) -> Result<PlainText, A::Error> {
                while items.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(PlainText(None))
            }
        }
        deserializer.deserialize_any(Text)
    }
}

/// Whether a header sets hooks. `None` when it is not valid YAML.
pub fn frontmatter_has_hooks(header: &str) -> Option<bool> {
    let fields: Frontmatter = serde_yaml::from_str(header).ok()?;
    Some(fields.hooks.is_some())
}

/// Stops at the closing delimiter so that scans do not load the document body.
fn read_skill_frontmatter(reader: impl BufRead) -> (String, String) {
    let mut lines = reader
        .lines()
        .map_while(Result::ok)
        .skip_while(|line| line.trim_start_matches('\u{feff}').trim().is_empty());
    let opens = lines
        .next()
        .is_some_and(|line| line.trim_start_matches('\u{feff}').trim() == "---");
    if !opens {
        return (String::new(), String::new());
    }
    let mut header = String::new();
    for line in lines {
        if line.trim_end() == "---" {
            let fields: Frontmatter = serde_yaml::from_str(&header).unwrap_or_default();
            return (
                frontmatter_text(&fields.name, &header, "name"),
                frontmatter_text(&fields.description, &header, "description"),
            );
        }
        header.push_str(&line);
        header.push('\n');
    }
    (String::new(), String::new())
}

fn frontmatter_text(value: &PlainText, header: &str, field: &str) -> String {
    match &value.0 {
        Some(text) => join_lines(text.lines()),
        None => unindented_field(header, field),
    }
}

/// Many skills have headers that are not valid YAML, such as an unquoted colon in the
/// description. Read the field by line so that they keep their name and description.
fn unindented_field(header: &str, field: &str) -> String {
    let mut lines = header.lines();
    let Some(value) = lines.find_map(|line| line.strip_prefix(field)?.strip_prefix(':')) else {
        return String::new();
    };
    let value = value.trim();
    if value.starts_with(['>', '|']) {
        return join_lines(
            lines.take_while(|line| line.trim().is_empty() || line.starts_with([' ', '\t'])),
        );
    }
    value.trim_matches('"').trim_matches('\'').to_string()
}

fn join_lines<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    lines
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn read_member_display_info(skill_md: &Path, fallback_name: &str) -> (String, String) {
    let Ok(content) = fs::read_to_string(skill_md) else {
        return (fallback_name.to_string(), String::new());
    };
    let (name, description) = parse_skill_frontmatter(&content);
    if name.is_empty() {
        (fallback_name.to_string(), description)
    } else {
        (name, description)
    }
}

fn package_member_kind(relative_path: &Path) -> String {
    let first = relative_path
        .components()
        .next()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .unwrap_or_default();
    match first.as_str() {
        "agents" => "agent",
        "commands" => "command",
        "workflows" => "workflow",
        "references" => "reference",
        _ => "skill",
    }
    .to_string()
}

fn collect_package_member_dirs(root: &Path, dir: &Path, output: &mut Vec<PathBuf>, protected: &ProtectedSources) {
    if protected.blocks(dir, false) {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if protected.blocks(&path, false) || !path.is_dir() {
            continue;
        }
        if path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'))
        {
            continue;
        }
        let skill_file = path.join("SKILL.md");
        if !protected.blocks(&skill_file, false) && skill_file.exists() && path != root {
            output.push(path.clone());
        }
        collect_package_member_dirs(root, &path, output, protected);
    }
}

/// Detect package membership for display context only. This intentionally does
/// not validate package health; unusual child layout simply yields fewer
/// display members.
pub fn detect_skill_package_info(skill_root: &Path) -> Option<SkillPackageInfo> {
    detect_package_with_policy(skill_root, &ProtectedSources::current())
}

fn detect_package_with_policy(skill_root: &Path, protected: &ProtectedSources) -> Option<SkillPackageInfo> {
    let skill_file = skill_root.join("SKILL.md");
    if protected.blocks(skill_root, false) || protected.blocks(&skill_file, false)
        || !skill_root.is_dir() || !skill_file.exists()
    {
        return None;
    }

    let mut member_dirs = Vec::new();
    for dir_name in ["commands", "agents", "workflows", "references"] {
        let member_root = skill_root.join(dir_name);
        if member_root.is_dir() {
            collect_package_member_dirs(skill_root, &member_root, &mut member_dirs, protected);
        }
    }

    let Ok(entries) = fs::read_dir(skill_root) else {
        return None;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if protected.blocks(&path, false) || !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.')
            || matches!(
                name.as_str(),
                "commands" | "agents" | "workflows" | "references" | "scripts"
            )
        {
            continue;
        }
        let skill_file = path.join("SKILL.md");
        if !protected.blocks(&skill_file, false) && skill_file.exists() {
            member_dirs.push(path);
        }
    }

    member_dirs.sort();
    member_dirs.dedup();
    if member_dirs.is_empty() {
        return None;
    }

    let mut members = member_dirs
        .into_iter()
        .map(|path| {
            let relative_path = path
                .strip_prefix(skill_root)
                .unwrap_or(&path)
                .to_string_lossy()
                .to_string();
            let fallback = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| relative_path.clone());
            let (display_name, description) =
                read_member_display_info(&path.join("SKILL.md"), &fallback);
            SkillPackageMember {
                name: fallback,
                display_name,
                description,
                kind: package_member_kind(Path::new(&relative_path)),
                relative_path,
            }
        })
        .collect::<Vec<_>>();
    members.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then_with(|| a.relative_path.cmp(&b.relative_path))
    });

    Some(SkillPackageInfo {
        is_package: true,
        member_count: members.len(),
        members,
    })
}

fn collect_skill_infos(
    dir: &Path,
    tool_id: &str,
    skills: &mut Vec<SkillInfo>,
    protected: &ProtectedSources,
) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if protected.blocks(&path, false) {
            continue;
        }
        let skill_name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        // Skip hidden directories (e.g. .git, .venv)
        if skill_name.starts_with('.') {
            continue;
        }

        let is_symlink = entry
            .file_type()
            .map(|file_type| file_type.is_symlink())
            .unwrap_or(false);
        if is_symlink && !path.exists() {
            skills.push(SkillInfo {
                name: skill_name.clone(),
                display_name: skill_name,
                description: String::new(),
                path: path.to_string_lossy().to_string(),
                tool_id: tool_id.to_string(),
                has_scripts: false,
                broken_symlink: true,
                package: None,
                files: vec![],
                skill_md_content: String::new(),
            });
            continue;
        }
        if !path.is_dir() {
            continue;
        }

        let skill_md = path.join("SKILL.md");
        if protected.blocks(&skill_md, false) {
            continue;
        }
        if skill_md.exists() {
            // Only directories with their own SKILL.md are skills. Once a skill
            // root is found, its nested directories stay inside that skill.
            let (parsed_name, description) = fs::File::open(&skill_md)
                .map(|file| read_skill_frontmatter(BufReader::new(file)))
                .unwrap_or_default();
            let display_name = if parsed_name.is_empty() {
                skill_name.clone()
            } else {
                parsed_name
            };
            let has_scripts = path.join("scripts").is_dir();
            let package = detect_package_with_policy(&path, protected);

            skills.push(SkillInfo {
                name: skill_name,
                display_name,
                description,
                path: path.to_string_lossy().to_string(),
                tool_id: tool_id.to_string(),
                has_scripts,
                broken_symlink: false,
                package,
                files: vec![],                   // loaded on demand
                skill_md_content: String::new(), // loaded on demand
            });
            continue;
        }

        if !is_symlink {
            collect_skill_infos(&path, tool_id, skills, protected);
        }
    }
}

/// Scan a skills directory and return lightweight SkillInfo for each skill found
/// Only reads name/description from frontmatter — skips full content and file listing for speed
pub fn scan_skills_dir(dir: &Path, tool_id: &str) -> Vec<SkillInfo> {
    let mut skills = vec![];
    let protected = ProtectedSources::current();
    if protected.blocks(dir, false) || !dir.exists() {
        return skills;
    }
    collect_skill_infos(dir, tool_id, &mut skills, &protected);

    skills.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    skills
}

/// Load full skill details (content + file list) — called on demand
pub fn load_skill_full(skill_path: &Path) -> (String, Vec<String>) {
    let protected = ProtectedSources::current();
    if protected.blocks(skill_path, false) {
        return (String::new(), Vec::new());
    }
    let skill_md = skill_path.join("SKILL.md");
    let content = if !protected.blocks(&skill_md, false) && skill_md.exists() {
        fs::read_to_string(&skill_md).unwrap_or_default()
    } else {
        let readme = skill_path.join("README.md");
        if !protected.blocks(&readme, false) && readme.exists() {
            fs::read_to_string(&readme).unwrap_or_default()
        } else {
            String::new()
        }
    };
    let files = list_files_recursive(skill_path, skill_path, &protected);
    (content, files)
}

fn list_files_recursive(dir: &Path, base: &Path, protected: &ProtectedSources) -> Vec<String> {
    let mut files = vec![];
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if protected.blocks(&path, false) {
                continue;
            }
            let relative = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .to_string();
            if path.is_dir() {
                files.extend(list_files_recursive(&path, base, protected));
            } else {
                files.push(relative);
            }
        }
    }
    files.sort();
    files
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum McpServerActivationState {
    Enabled,
    Disabled,
    Unknown,
}

impl Default for McpServerActivationState {
    fn default() -> Self {
        Self::Unknown
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerInfo {
    pub name: String,
    pub server_type: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub env_keys: Vec<String>,
    pub url: Option<String>,
    pub enabled: bool,
    #[serde(default)]
    pub activation_state: McpServerActivationState,
    pub description: Option<String>,
    /// Digest of the full address, so the UI can tell equal addresses apart from equal hosts
    /// without receiving paths or query values that may hold credentials.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address_key: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    // === parse_skill_frontmatter tests ===

    #[test]
    fn repeated_values_in_a_header_are_not_expanded() {
        // Building every copy would take about 4 GB.
        let long = "x".repeat(100_000);
        let copies = "*a,".repeat(40_000);
        let header = format!("---\nx: &a {long}\ny: [{copies}]\nname: ok\ndescription: [{copies}]\n---\n");
        let started = std::time::Instant::now();
        assert_eq!(parse_skill_frontmatter(&header).0, "ok");
        assert!(started.elapsed().as_secs() < 5);
    }

    #[test]
    fn standard_frontmatter() {
        let (name, desc) =
            parse_skill_frontmatter("---\nname: foo\ndescription: bar\n---\n# Content");
        assert_eq!(name, "foo");
        assert_eq!(desc, "bar");
    }

    #[test]
    fn quoted_name() {
        let (name, _) = parse_skill_frontmatter("---\nname: \"my skill\"\n---");
        assert_eq!(name, "my skill");
    }

    #[test]
    fn single_quoted_name() {
        let (name, _) = parse_skill_frontmatter("---\nname: 'my skill'\n---");
        assert_eq!(name, "my skill");
    }

    #[test]
    fn block_scalar_folded() {
        let (_, desc) = parse_skill_frontmatter("---\ndescription: >\n  line1\n  line2\n---");
        assert_eq!(desc, "line1 line2");
    }

    #[test]
    fn block_scalar_folded_strip() {
        let (_, desc) = parse_skill_frontmatter("---\ndescription: >-\n  line1\n  line2\n---");
        assert_eq!(desc, "line1 line2");
    }

    #[test]
    fn block_scalar_literal() {
        let (_, desc) = parse_skill_frontmatter("---\ndescription: |\n  line1\n  line2\n---");
        assert_eq!(desc, "line1 line2");
    }

    #[test]
    fn no_frontmatter() {
        let (name, desc) = parse_skill_frontmatter("# Hello World");
        assert_eq!(name, "");
        assert_eq!(desc, "");
    }

    #[test]
    fn empty_content() {
        let (name, desc) = parse_skill_frontmatter("");
        assert_eq!(name, "");
        assert_eq!(desc, "");
    }

    #[test]
    fn unclosed_frontmatter() {
        let (name, desc) = parse_skill_frontmatter("---\nname: foo\n");
        assert_eq!(name, "");
        assert_eq!(desc, "");
    }

    #[test]
    fn only_name_no_desc() {
        let (name, desc) = parse_skill_frontmatter("---\nname: foo\n---");
        assert_eq!(name, "foo");
        assert_eq!(desc, "");
    }

    #[test]
    fn multiline_desc_then_name() {
        let (name, desc) =
            parse_skill_frontmatter("---\ndescription: >\n  some text\nname: bar\n---");
        assert_eq!(name, "bar");
        assert_eq!(desc, "some text");
    }

    #[test]
    fn nested_fields_do_not_replace_top_level_metadata() {
        let nested = "metadata:\n  env:\n    - name: API_KEY\n      description: API key for higher rate limits.\n    -\n      name: OTHER\n      description: other\n";
        // The second header is invalid YAML because of the unquoted colon.
        for description in ["Search the web", "Use when: searching the web"] {
            let header = format!("---\nname: search\ndescription: {description}\n{nested}---\n");
            assert_eq!(
                parse_skill_frontmatter(&header),
                ("search".to_string(), description.to_string())
            );
        }
        let header = format!("---\n{nested}---\n");
        assert_eq!(
            parse_skill_frontmatter(&header),
            (String::new(), String::new())
        );
    }

    #[test]
    fn delimiter_must_be_a_whole_unindented_line() {
        let (name, desc) = parse_skill_frontmatter(
            "---\ndescription: >\n  before --- after\n  ---\n  end\nname: foo\n---\n# Body",
        );
        assert_eq!(name, "foo");
        assert_eq!(desc, "before --- after --- end");
    }

    #[test]
    fn plain_and_quoted_descriptions_may_span_lines() {
        for header in [
            "---\r\ndescription: line1\r\n  line2\r\n---\r\n",
            "\u{feff}---\ndescription: \"line1\n  line2\"\n---\n",
            "---\ndescription: |2-\n  line1\n  line2\n---\n",
        ] {
            assert_eq!(parse_skill_frontmatter(header).1, "line1 line2");
        }
    }

    #[test]
    fn invalid_yaml_still_shows_readable_top_level_fields() {
        let (name, desc) = parse_skill_frontmatter(
            "---\nname: foo\nhint: a: b\ndescription: >-\n  line1\n  line2\n---\n",
        );
        assert_eq!(name, "foo");
        assert_eq!(desc, "line1 line2");
        assert_eq!(parse_skill_frontmatter("---\nname: 123\n---\n").0, "123");
    }

    #[test]
    fn scan_reads_fields_after_a_long_header() {
        let dir = tempfile::tempdir().unwrap();
        let skill = dir.path().join("long-header");
        fs::create_dir(&skill).unwrap();
        let tags = "  - tag\n".repeat(40);
        fs::write(
            skill.join("SKILL.md"),
            format!("---\ntags:\n{tags}name: Long\ndescription: found\n---\n# Body"),
        )
        .unwrap();

        let result = scan_skills_dir(dir.path(), "test");
        assert_eq!(result[0].display_name, "Long");
        assert_eq!(result[0].description, "found");
    }

    // === scan_skills_dir tests ===

    #[test]
    fn scan_empty_dir() {
        let dir = tempfile::tempdir().unwrap();
        let result = scan_skills_dir(dir.path(), "test");
        assert!(result.is_empty());
    }

    #[test]
    fn scan_nonexistent_dir() {
        let result = scan_skills_dir(Path::new("/nonexistent/path/xyz"), "test");
        assert!(result.is_empty());
    }

    #[test]
    fn scan_with_skills() {
        let dir = tempfile::tempdir().unwrap();
        // Create two skill dirs
        let skill_a = dir.path().join("skill-a");
        let skill_b = dir.path().join("skill-b");
        fs::create_dir(&skill_a).unwrap();
        fs::create_dir(&skill_b).unwrap();
        fs::write(
            skill_a.join("SKILL.md"),
            "---\nname: Alpha\ndescription: first\n---",
        )
        .unwrap();
        fs::write(
            skill_b.join("SKILL.md"),
            "---\nname: Beta\ndescription: second\n---",
        )
        .unwrap();

        let result = scan_skills_dir(dir.path(), "test-tool");
        assert_eq!(result.len(), 2);
        // name is directory id; display_name comes from frontmatter
        assert_eq!(result[0].name, "skill-a");
        assert_eq!(result[0].display_name, "Alpha");
        assert_eq!(result[1].name, "skill-b");
        assert_eq!(result[1].display_name, "Beta");
        assert_eq!(result[0].tool_id, "test-tool");
    }

    #[test]
    fn scan_skips_files() {
        let dir = tempfile::tempdir().unwrap();
        // Create a regular file (not a dir) — should be skipped
        fs::write(dir.path().join("not-a-skill.txt"), "hello").unwrap();
        let result = scan_skills_dir(dir.path(), "test");
        assert!(result.is_empty());
    }

    #[test]
    fn scan_detects_scripts_dir() {
        let dir = tempfile::tempdir().unwrap();
        let skill = dir.path().join("my-skill");
        fs::create_dir(&skill).unwrap();
        fs::create_dir(skill.join("scripts")).unwrap();
        fs::write(skill.join("SKILL.md"), "---\nname: test\n---").unwrap();

        let result = scan_skills_dir(dir.path(), "t");
        assert_eq!(result.len(), 1);
        assert!(result[0].has_scripts);
    }

    #[test]
    fn scan_detects_package_members_without_flattening_children() {
        let dir = tempfile::tempdir().unwrap();
        let skill = dir.path().join("gsd");
        fs::create_dir_all(skill.join("commands/plan")).unwrap();
        fs::create_dir_all(skill.join("agents/executor")).unwrap();
        fs::write(skill.join("SKILL.md"), "---\nname: GSD\n---").unwrap();
        fs::write(
            skill.join("commands/plan/SKILL.md"),
            "---\nname: Plan\ndescription: plan work\n---",
        )
        .unwrap();
        fs::write(
            skill.join("agents/executor/SKILL.md"),
            "---\nname: Executor\n---",
        )
        .unwrap();

        let result = scan_skills_dir(dir.path(), "test");
        assert_eq!(result.len(), 1);
        let package = result[0].package.as_ref().expect("package info");
        assert!(package.is_package);
        assert_eq!(package.member_count, 2);
        assert!(package
            .members
            .iter()
            .any(|member| member.kind == "command" && member.display_name == "Plan"));
        assert!(package
            .members
            .iter()
            .any(|member| member.kind == "agent" && member.display_name == "Executor"));
    }

    #[test]
    fn scan_no_skill_md_is_not_reported() {
        let dir = tempfile::tempdir().unwrap();
        let skill = dir.path().join("fallback-name");
        fs::create_dir(&skill).unwrap();
        // No SKILL.md

        let result = scan_skills_dir(dir.path(), "t");
        assert!(result.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn scan_keeps_broken_symlink_as_abnormal_skill_info() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("broken-skill");
        std::os::unix::fs::symlink(dir.path().join("missing-target"), &link).unwrap();

        let result = scan_skills_dir(dir.path(), "test-tool");

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].name, "broken-skill");
        assert_eq!(result[0].path, link.to_string_lossy());
        assert_eq!(result[0].tool_id, "test-tool");
        assert!(result[0].broken_symlink);
        assert!(result[0].skill_md_content.is_empty());
    }

    #[test]
    fn scan_finds_nested_skills_and_stops_at_skill_roots() {
        let dir = tempfile::tempdir().unwrap();

        let nested_skill = dir.path().join("devops").join("webhook-subscriptions");
        fs::create_dir_all(&nested_skill).unwrap();
        fs::write(
            nested_skill.join("SKILL.md"),
            "---\nname: Webhook Subscriptions\ndescription: nested\n---",
        )
        .unwrap();

        let package_root = dir.path().join("packaged");
        fs::create_dir_all(package_root.join("inner")).unwrap();
        fs::write(package_root.join("SKILL.md"), "---\nname: Packaged\n---").unwrap();
        fs::write(
            package_root.join("inner").join("SKILL.md"),
            "---\nname: Inner\n---",
        )
        .unwrap();

        let result = scan_skills_dir(dir.path(), "test");
        let names: std::collections::HashSet<_> =
            result.iter().map(|skill| skill.name.as_str()).collect();

        assert!(names.contains("webhook-subscriptions"));
        assert!(names.contains("packaged"));
        assert!(!names.contains("devops"));
        assert!(!names.contains("inner"));
    }
}
