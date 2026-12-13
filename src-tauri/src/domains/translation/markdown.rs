// Purpose: Rebuild translations from original source offsets, keeping Markdown syntax out of machine translation.
use super::frontmatter::{self, Description};
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

static PROTECTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?x)
    (?:https?://|www\.)\S+ |
    [\w.+-]+@[\w.-]+\.\w+ |
    (?:[A-Za-z]:\\|(?:[~.]?\./|~/|/)|[\w.-]+/)[^\s，。；]+ |
    (?:\b(?:git|npm|npx|pnpm|yarn|cargo|pip|python3?|brew|sudo|curl|bash|sh|chmod|mkdir|cd|rm|cp|mv|ls)\s+)[^\n，。；]+ |
    --?[A-Za-z][\w-]* |
    \$\{?[\w.-]+\}? |
    \b[A-Za-z0-9_-]+\.[a-zA-Z0-9_.-]+\b |
    \b[A-Za-z0-9]+(?:[_-][A-Za-z0-9]+)+\b"
).unwrap()
});
static CHINESE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\p{Han}").unwrap());

pub(super) struct Document<'a> {
    header: &'a str,
    description: Option<Description<'a>>,
    description_spans: Vec<Range<usize>>,
    body: &'a str,
    body_spans: Vec<Range<usize>>,
}

impl<'a> Document<'a> {
    pub(super) fn new(source: &'a str, target: &str) -> Self {
        let (header, body) = frontmatter::split(source);
        let description = Description::parse(header);
        let description_spans = description
            .as_ref()
            .map(|d| prose_spans(&d.text, target))
            .unwrap_or_default();
        Self {
            header,
            description,
            description_spans,
            body,
            body_spans: prose_spans(body, target),
        }
    }

    pub(super) fn texts(&self) -> Vec<&str> {
        let mut texts = Vec::new();
        if let Some(description) = &self.description {
            texts.extend(
                self.description_spans
                    .iter()
                    .map(|r| &description.text[r.clone()]),
            );
        }
        texts.extend(self.body_spans.iter().map(|r| &self.body[r.clone()]));
        texts
    }

    pub(super) fn restore(&self, translations: Vec<String>) -> Result<String, String> {
        if translations.len() != self.description_spans.len() + self.body_spans.len() {
            return Err("translation_incomplete".into());
        }
        let (intro, body) = translations.split_at(self.description_spans.len());
        let mut output = match &self.description {
            Some(description) => {
                let text = restore_text(&description.text, &self.description_spans, intro, false)?;
                description.render(&text)
            }
            None => self.header.to_owned(),
        };
        output.push_str(&restore_text(self.body, &self.body_spans, body, true)?);
        Ok(output)
    }
}

fn prose_spans(source: &str, target: &str) -> Vec<Range<usize>> {
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS
        | Options::ENABLE_MATH;
    let mut spans = Vec::new();
    let mut protected = None;
    for (event, range) in Parser::new_ext(source, opts).into_offset_iter() {
        if let Some(end) = protected {
            if matches!(event, Event::End(tag) if tag == end) {
                protected = None;
            }
            continue;
        }
        match event {
            Event::Start(
                tag @ (Tag::CodeBlock(_)
                | Tag::HtmlBlock
                | Tag::MetadataBlock(_)
                | Tag::Image { .. }
                | Tag::Link {
                    link_type: LinkType::Autolink | LinkType::Email,
                    ..
                }),
            ) => {
                protected = Some(tag.to_end());
            }
            Event::Text(text) if text.as_ref() == &source[range.clone()] => {
                let mut start = 0;
                for skip in PROTECTED
                    .find_iter(&text)
                    .map(|m| m.range())
                    .chain(std::iter::once(text.len()..text.len()))
                {
                    let raw = &text[start..skip.start];
                    let part = raw.trim();
                    let pos = range.start + start + raw.len() - raw.trim_start().len();
                    if (target == "en" && CHINESE.is_match(part))
                        || (target == "zh-CN" && part.bytes().any(|b| b.is_ascii_alphabetic()))
                    {
                        spans.push(pos..pos + part.len());
                    }
                    start = skip.end;
                }
            }
            _ => {}
        }
    }
    spans
}

fn restore_text(
    source: &str,
    spans: &[Range<usize>],
    translations: &[String],
    markdown: bool,
) -> Result<String, String> {
    let mut output = String::with_capacity(source.len());
    let mut cursor = 0;
    for (span, value) in spans.iter().zip(translations) {
        if value.trim().is_empty() {
            return Err("translation_incomplete".into());
        }
        output.push_str(&source[cursor..span.start]);
        // Treat responses as inline text. In particular a provider cannot add a link or table cell.
        for c in value.trim().chars() {
            if markdown && "\\\x60*_{}[]<>()#|~!".contains(c) {
                output.push('\\');
            }
            output.push(if c.is_control() { ' ' } else { c });
        }
        cursor = span.end;
    }
    output.push_str(&source[cursor..]);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_folded_description_as_prose_and_keeps_every_other_field() {
        let md = "---\r\nname: 示例\r\ndescription: >- # Notes\r\n  Create polished designs\r\n  for apps and sites.\r\nmetadata:\r\n  description: Internal note\r\nallowed-tools: Read Write\r\n---\r\n\r\n# Design\r\n";
        let doc = Document::new(md, "zh-CN");
        assert_eq!(
            doc.texts(),
            ["Create polished designs for apps and sites.", "Design"]
        );
        assert_eq!(
            doc.restore(vec!["为应用和网站制作精美设计。".into(), "设计".into()])
                .unwrap(),
            md.replace(
                "Create polished designs\r\n  for apps and sites.",
                "为应用和网站制作精美设计。"
            )
            .replace("# Design", "# 设计")
        );
        assert!(doc.restore(vec!["设计".into()]).is_err());
        assert!(doc.restore(vec![String::new(), "设计".into()]).is_err());
    }

    #[test]
    fn keeps_paragraph_breaks_and_yaml_markers_in_block_descriptions() {
        let md = "---\ndescription: >+ # guidance\n  Read this\n  paragraph.\n\n  Then start.\n\nversion: 2\n---\n";
        let doc = Document::new(md, "zh-CN");
        assert_eq!(doc.texts(), ["Read this paragraph.", "Then start."]);
        let translated = doc
            .restore(vec!["请阅读这段文字。".into(), "然后开始。".into()])
            .unwrap();
        assert_eq!(translated, "---\ndescription: >+ # guidance\n  请阅读这段文字。\n\n  然后开始。\n\nversion: 2\n---\n");
    }

    #[test]
    fn protects_paths_code_and_commands_inside_the_description() {
        let md = "---\ndescription: |-\n  Read ./docs/guide.md\n  Use \x60build\x60 or npm run check\n  Visit https://example.org\nname: Docs\n---\n";
        let doc = Document::new(md, "zh-CN");
        assert_eq!(doc.texts(), ["Read", "Use", "or", "Visit"]);
        assert_eq!(doc.restore(vec!["阅读".into(), "使用".into(), "或".into(), "访问".into()]).unwrap(),
            "---\ndescription: |-\n  阅读 ./docs/guide.md\n  使用 \x60build\x60 或 npm run check\n  访问 https://example.org\nname: Docs\n---\n");
    }

    #[test]
    fn preserves_quoted_description_comments_and_escapes_yaml_not_markdown() {
        for (field, expected) in [
            ("'介绍'  # 'note'", "'Reader''s [guide]'  # 'note'"),
            ("\"介绍\"  # \"note\"", "\"Reader's [guide]\"  # \"note\""),
            ("介绍 # note", "Reader's [guide] # note"),
        ] {
            let md = format!("---\nname: 中文\n\"description\": {field}\n---");
            let doc = Document::new(&md, "en");
            assert_eq!(doc.texts(), ["介绍"]);
            assert_eq!(
                doc.restore(vec!["Reader's [guide]".into()]).unwrap(),
                md.replace(field, expected)
            );
        }
        let doc = Document::new("---\ndescription: Hello\nname: Original\n---\n", "zh-CN");
        assert_eq!(
            doc.restore(vec!["标题: #1\nname: bad".into()]).unwrap(),
            "---\ndescription: \"标题: #1 name: bad\"\nname: Original\n---\n"
        );
    }

    #[test]
    fn leaves_nested_ambiguous_and_non_text_descriptions_alone() {
        for header in [
            "description: 中文",
            "name: description\nother: Keep me",
            "metadata:\n  description: Nested",
            "example: |\n  description: Not a field",
            "description: [one, two]",
            "description: true",
            "description: null",
            "description: ''",
            "description: First\ndescription: Second",
            "name: &n Secret\ndescription: *n",
            "description: &alias Shared\nother: *alias",
            "description: [invalid",
        ] {
            let md = format!("---\n{header}\n---\n# Start");
            let doc = Document::new(&md, "zh-CN");
            assert_eq!(doc.texts(), ["Start"], "{header}");
            assert_eq!(
                doc.restore(vec!["开始".into()]).unwrap(),
                md.replace("# Start", "# 开始")
            );
        }
    }

    #[test]
    fn only_prose_leaves_the_document() {
        let md = "---\nname: demo\n---\n# Start\n\nRead [docs](https://example.org) and \x60run\x60.\n\n~~~sh\necho test\n~~~\n\nUse ./docs/guide.md\n\n| Name | Command |\n| --- | --- |\n| Hello | \x60ls\x60 |\n";
        let doc = Document::new(md, "zh-CN");
        assert_eq!(
            doc.texts(),
            ["Start", "Read", "docs", "and", "Use", "Name", "Command", "Hello"]
        );
        assert_eq!(
            doc.restore(doc.texts().iter().map(|s| s.to_string()).collect())
                .unwrap(),
            md
        );
        assert!(doc.restore(vec![]).is_err());
    }

    #[test]
    fn skip_code_commands_and_target_language_and_escape_provider_markup() {
        let doc = Document::new(
            "中文\n\n    code\n\nRun npm run verify\n\n<https://example.org>",
            "zh-CN",
        );
        assert_eq!(doc.texts(), ["Run"]);
        assert!(doc
            .restore(vec!["[go](fake)\n|".into()])
            .unwrap()
            .contains(r"\[go\]\(fake\) \|"));
        assert_eq!(Document::new("English\n\n**中文**", "en").texts(), ["中文"]);
    }
}
