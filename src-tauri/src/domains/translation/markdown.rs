// Purpose: Rebuild translations from original source offsets, keeping Markdown syntax out of machine translation.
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
    source: &'a str,
    spans: Vec<Range<usize>>,
}

impl<'a> Document<'a> {
    pub(super) fn new(source: &'a str, target: &str) -> Self {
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
        Self { source, spans }
    }

    pub(super) fn texts(&self) -> Vec<&'a str> {
        self.spans.iter().map(|r| &self.source[r.clone()]).collect()
    }

    pub(super) fn restore(&self, translations: Vec<String>) -> Result<String, String> {
        if translations.len() != self.spans.len() {
            return Err("translation_incomplete".into());
        }
        let mut output = String::with_capacity(self.source.len());
        let mut cursor = 0;
        for (span, value) in self.spans.iter().zip(translations) {
            if value.trim().is_empty() {
                return Err("translation_incomplete".into());
            }
            output.push_str(&self.source[cursor..span.start]);
            // Treat responses as inline text. In particular a provider cannot add a link or table cell.
            for c in value.trim().chars() {
                if "\\\x60*_{}[]<>()#|~!".contains(c) {
                    output.push('\\');
                }
                output.push(if c.is_control() { ' ' } else { c });
            }
            cursor = span.end;
        }
        output.push_str(&self.source[cursor..]);
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
