// Purpose: Show a JSON entry flush left, and put it back at the depth it has in its file.
//! A JSON string cannot span lines, so the spaces a line starts with never belong to a value.

use super::ToolCapabilityFormat;

fn is_json(format: &ToolCapabilityFormat) -> bool {
    matches!(
        format,
        ToolCapabilityFormat::Json | ToolCapabilityFormat::Jsonc
    )
}

/// What every line after the first starts with. The first line follows the entry's name.
fn depth(entry: &str) -> &str {
    let lines = entry
        .split('\n')
        .skip(1)
        .filter(|line| !line.trim().is_empty());
    let mut shared: Option<&str> = None;
    for line in lines {
        let own = &line[..line.len() - line.trim_start_matches([' ', '\t']).len()];
        shared = Some(match shared {
            None => own,
            Some(before) => {
                let same = before.bytes().zip(own.bytes()).take_while(|(a, b)| a == b);
                &before[..same.count()]
            }
        });
    }
    shared.unwrap_or_default()
}

fn each_later_line(text: &str, change: impl Fn(&str) -> String) -> String {
    let mut lines = text.split('\n');
    let mut changed = lines.next().unwrap_or_default().to_string();
    for line in lines {
        changed.push('\n');
        if line.trim().is_empty() {
            changed.push_str(line);
        } else {
            changed.push_str(&change(line));
        }
    }
    changed
}

pub(crate) fn flush_left(format: &ToolCapabilityFormat, entry: &str) -> String {
    if !is_json(format) {
        return entry.to_string();
    }
    let depth = depth(entry);
    each_later_line(entry, |line| line[depth.len()..].to_string())
}

/// `original` is the entry as the file has it.
pub(crate) fn as_deep_as(format: &ToolCapabilityFormat, original: &str, edited: &str) -> String {
    if !is_json(format) {
        return edited.to_string();
    }
    let depth = depth(original);
    each_later_line(edited.trim(), |line| format!("{depth}{line}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: ToolCapabilityFormat = ToolCapabilityFormat::Json;

    #[test]
    fn an_entry_reads_flush_left_and_returns_to_its_depth() {
        for entry in [
            "{\n      \"command\": \"x\",\n\n      \"env\": {\n        \"A\": \"1\"\n      }\n    }",
            "{\n\t\t\t\"command\": \"x\"\n\t\t}",
            "{\n  \"command\": \"x\"\n}",
            "{\n\t\"a\": 1,\n    \"b\": 2\n  }",
            r#"{"command":"x"}"#,
        ] {
            let shown = flush_left(&JSON, entry);
            assert!(shown.starts_with('{') && shown.ends_with('}'));
            assert_eq!(as_deep_as(&JSON, entry, &shown), entry);
        }
        let shown = flush_left(&JSON, "{\n      \"command\": \"x\"\n    }");
        assert_eq!(shown, "{\n  \"command\": \"x\"\n}");
    }

    #[test]
    fn other_formats_stay_as_written() {
        let text = "a:\n    b: |\n      text";
        assert_eq!(flush_left(&ToolCapabilityFormat::Yaml, text), text);
        assert_eq!(as_deep_as(&ToolCapabilityFormat::Yaml, text, text), text);
    }
}
