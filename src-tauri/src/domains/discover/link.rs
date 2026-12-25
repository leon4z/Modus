//! Understands the GitHub and skills.sh addresses people paste.

/// A repository, and optionally a branch with a folder. GitHub puts both in one path, and a
/// branch name can contain slashes, so `rest` keeps them together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub owner: String,
    pub repo: String,
    pub rest: Vec<String>,
    /// The skill named by a skills.sh address.
    pub skill: Option<String>,
}

fn plain(part: &str) -> bool {
    !part.is_empty()
        && part != "."
        && part != ".."
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

/// Text that names a repository or a file. It may be private, so it is never searched for.
pub fn is_private(text: &str) -> bool {
    let text = text.trim();
    let lower = text.to_lowercase();
    let start = text.trim_start_matches(['"', '\'', '`']);
    ["/", "~", "./", "../"]
        .iter()
        .any(|part| start.starts_with(part))
        || ["://", "git@", "github.com", "skills.sh/"]
            .iter()
            .any(|part| lower.contains(part))
        || (text.contains(['/', '\\']) && !text.contains(char::is_whitespace))
}

pub fn parse(text: &str) -> Option<Link> {
    let text = text.trim();
    let text = text.split(['?', '#']).next()?.trim_end_matches('/');
    let (host, path) = if let Some(path) = text.strip_prefix("git@github.com:") {
        ("github.com", path)
    } else if let Some((scheme, rest)) = text.split_once("://") {
        if !matches!(scheme, "https" | "http" | "git" | "ssh") {
            return None;
        }
        rest.strip_prefix("git@").unwrap_or(rest).split_once('/')?
    } else {
        [
            "github.com/",
            "www.github.com/",
            "skills.sh/",
            "www.skills.sh/",
        ]
        .iter()
        .find_map(|host| Some((host.trim_end_matches('/'), text.strip_prefix(host)?)))
        .unwrap_or(("", text))
    };
    let mut parts = path.split('/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    let rest: Vec<&str> = parts.collect();
    if !plain(owner) || !plain(repo) {
        return None;
    }
    let mut link = Link {
        owner: owner.into(),
        repo: repo.into(),
        rest: Vec::new(),
        skill: None,
    };
    match (host.trim_start_matches("www."), rest.as_slice()) {
        (_, []) => {}
        ("github.com", ["tree" | "blob", rest @ ..]) if !rest.is_empty() => {
            link.rest = rest
                .iter()
                .map(|part| decode(part))
                .collect::<Option<_>>()?;
        }
        // Issues, releases and other pages still name a repository.
        ("github.com", _) => {}
        ("skills.sh", [skill]) => link.skill = Some(decode(skill)?),
        _ => return None,
    }
    matches!(
        host.trim_start_matches("www."),
        "github.com" | "skills.sh" | ""
    )
    .then_some(link)
}

/// One path part of a pasted address, with `%20` and the like resolved.
fn decode(part: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut rest = part.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let pair = [rest.next()?, rest.next()?];
            bytes.push(u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    let part = String::from_utf8(bytes).ok()?;
    let safe = !part.is_empty()
        && part != "."
        && part != ".."
        && !part.contains(['/', '\\'])
        && !part.chars().any(char::is_control);
    safe.then_some(part)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(text: &str) -> Option<(String, Vec<String>, Option<String>)> {
        let link = parse(text)?;
        Some((
            format!("{}/{}", link.owner, link.repo),
            link.rest,
            link.skill,
        ))
    }

    #[test]
    fn reads_the_forms_people_paste() {
        let whole = Some(("a/b.c".to_string(), vec![], None));
        for text in [
            "a/b.c",
            " https://github.com/a/b.c/ ",
            "github.com/a/b.c.git",
            "git@github.com:a/b.c.git",
            "https://www.github.com/a/b.c?tab=readme#top",
            "https://github.com/a/b.c/issues/3",
            "https://skills.sh/a/b.c",
        ] {
            assert_eq!(seen(text), whole, "{text}");
        }
        assert_eq!(
            seen("https://github.com/a/b/tree/main/skills/my%20skill"),
            Some((
                "a/b".into(),
                vec!["main".into(), "skills".into(), "my skill".into()],
                None
            ))
        );
        assert_eq!(
            seen("skills.sh/a/b/pdf"),
            Some(("a/b".into(), vec![], Some("pdf".into())))
        );
    }

    #[test]
    fn addresses_and_paths_are_not_search_words() {
        for text in [
            "me/secret/",
            "me/",
            "me/secret?tab=readme",
            "/Users/me/My Project",
            "~/work",
            "\"/Users/me/My Project\"",
            "./My Project/SKILL.md",
            "../a b/c",
            "file:///x",
            "see https://github.com/me/secret",
            "GitHub.com/me",
        ] {
            assert!(is_private(text), "{text}");
        }
        for text in ["pdf", "ci/cd pipelines", "c++", "github actions"] {
            assert!(!is_private(text), "{text}");
        }
    }

    #[test]
    fn refuses_other_places_and_paths_that_climb() {
        for text in [
            "",
            "pdf",
            "make pdf/docx files",
            "https://evil.dev/a/b",
            "https://github.com.evil.dev/a/b",
            "https://github.com/a",
            "https://github.com/../b",
            "https://github.com/a/b/tree/main/../x",
            "https://github.com/a/b/tree/main/%2e%2e/x",
            "https://github.com/a/b/tree/main/x%2fy",
            "file:///a/b",
            "a/b/c",
        ] {
            assert_eq!(seen(text), None, "{text}");
        }
    }
}
