// Purpose: Translate only the top-level Skill description, keeping the rest of the original header verbatim.
use saphyr::{MarkedYaml, SafelyIndex, YamlLoader};
use saphyr_parser::{Event, Parser, SpannedEventReceiver};

pub(super) fn split(source: &str) -> (&str, &str) {
    let mut lines = source.split_inclusive('\n');
    let first = lines.next().unwrap_or_default();
    let opener = first.trim_start_matches('\u{feff}').trim_end();
    if matches!(opener, "---" | "+++") {
        let mut end = first.len();
        for line in lines {
            end += line.len();
            let delimiter = line.trim_end();
            if delimiter == opener || (opener == "---" && delimiter == "...") {
                return source.split_at(end);
            }
        }
    }
    ("", source)
}

pub(super) struct Description<'a> {
    pub text: String,
    before: &'a str,
    original: &'a str,
    after: &'a str,
}

impl<'a> Description<'a> {
    pub(super) fn parse(header: &'a str) -> Option<Self> {
        let (_, rest) = header
            .trim_start_matches('\u{feff}')
            .strip_prefix("---")?
            .split_once('\n')?;
        let end = rest.trim_end().rfind('\n')? + 1;
        let yaml = &rest[..end];
        let mut loader = YamlLoader::<MarkedYaml>::default();
        // Never resolve aliases into another field's source range or recursively load untrusted trees.
        let mut depth = 0usize;
        for event in Parser::new_from_str(yaml) {
            let (event, span) = event.ok()?;
            match event {
                Event::MappingStart(..) | Event::SequenceStart(..) => depth += 1,
                Event::MappingEnd | Event::SequenceEnd => depth = depth.checked_sub(1)?,
                Event::Alias(_) => return None,
                _ => {}
            }
            if depth > 64 {
                return None;
            }
            loader.on_event(event, span);
            if loader.error().is_some() {
                return None;
            }
        }
        let docs = loader.into_documents();
        let [root] = docs.as_slice() else { return None };
        let node = root.get("description")?;
        let text = node.data.as_str()?.trim_matches('\n');
        if text.trim().is_empty() {
            return None;
        }
        // Saphyr offsets count characters, whereas Rust string ranges use UTF-8 bytes.
        let offset =
            |n| header.len() - rest.len() + yaml.chars().take(n).map(char::len_utf8).sum::<usize>();
        let start = offset(node.span.start.index());
        let raw = header.get(start..offset(node.span.end.index()))?.trim_end();
        let original = match raw.as_bytes().first()? {
            // Quoted scalar spans can include a trailing comment, even one containing quotes.
            b'\'' | b'"' => &raw[..quoted_len(raw)?],
            b'!' | b'&' | b'*' => return None,
            b'|' | b'>' if !raw.contains('\n') => return None,
            _ => raw,
        };
        Some(Self {
            text: text.to_owned(),
            before: &header[..start],
            original,
            after: &header[start + original.len()..],
        })
    }

    pub(super) fn render(&self, translated: &str) -> String {
        let raw = self.original;
        let value = if translated == self.text {
            raw.to_owned()
        } else if raw.starts_with(['|', '>']) {
            // Keep block indicators, inline comments, indentation and the source's line endings.
            let (indicator, content) = raw.split_once('\n').unwrap();
            let indent = &content[..content.len() - content.trim_start().len()];
            let newline = if indicator.ends_with('\r') {
                "\r\n"
            } else {
                "\n"
            };
            let padding = indent.rsplit('\n').next().unwrap_or_default();
            let mut value = format!("{indicator}\n{indent}");
            for (i, line) in translated.split('\n').enumerate() {
                if i > 0 {
                    value.push_str(newline);
                    if !line.is_empty() {
                        // A blank line in folded YAML represents one logical line break.
                        if raw.starts_with('>') {
                            value.push_str(newline);
                        }
                        value.push_str(padding);
                    }
                }
                value.push_str(line);
            }
            value
        } else if raw.starts_with('\'') && !translated.contains('\n') {
            format!("'{}'", translated.replace('\'', "''"))
        } else if !raw.starts_with(['\'', '"'])
            && !translated.contains(['\n', '\r'])
            && serde_yaml::from_str::<serde_yaml::Value>(translated)
                .ok()
                .as_ref()
                .and_then(|v| v.as_str())
                == Some(translated)
        {
            translated.to_owned()
        } else {
            // JSON string escaping also gives a safe double-quoted YAML scalar.
            serde_json::to_string(translated).expect("strings are serializable")
        };
        format!("{}{}{}", self.before, value, self.after)
    }
}

fn quoted_len(raw: &str) -> Option<usize> {
    let mut bytes = raw.bytes().enumerate().peekable();
    let (_, quote) = bytes.next()?;
    while let Some((i, byte)) = bytes.next() {
        if (quote == b'"' && byte == b'\\')
            || (quote == b'\'' && byte == quote && bytes.peek().is_some_and(|next| next.1 == quote))
        {
            bytes.next();
        } else if byte == quote {
            return Some(i + 1);
        }
    }
    None
}
