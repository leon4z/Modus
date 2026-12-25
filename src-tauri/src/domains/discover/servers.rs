//! Reads GitHub's MCP directory. An entry can ask for programs, arguments and addresses of any
//! kind. Only what Modus can write down completely is offered to be added, the rest is shown.
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// Something the user fills in. The value goes between `before` and `after`.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Input {
    /// `header` or `env`.
    place: &'static str,
    name: String,
    description: String,
    secret: bool,
    required: bool,
    before: String,
    after: String,
}

/// One way to run a server.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Way {
    transport: &'static str,
    url: String,
    command: &'static str,
    args: Vec<String>,
    headers: BTreeMap<String, String>,
    env: BTreeMap<String, String>,
    inputs: Vec<Input>,
}

#[derive(Debug, Serialize)]
pub struct Server {
    id: String,
    title: String,
    description: String,
    repo: String,
    homepage: String,
    /// Empty when Modus cannot add this server.
    ways: Vec<Way>,
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn is(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn https(address: &str) -> bool {
    reqwest::Url::parse(address).is_ok_and(|url| url.scheme() == "https")
        && !address.contains(['{', '}'])
}

/// Authors forget to mark keys, and a key must never show while it is typed.
fn sounds_secret(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["key", "token", "secret", "password", "auth", "credential"]
        .iter()
        .any(|word| name.contains(word))
}

/// Sorts headers or variables into fixed ones and ones to fill in. `None` when a required one
/// cannot be asked for as a single value.
fn fill(rows: &[Value], place: &'static str) -> Option<(BTreeMap<String, String>, Vec<Input>)> {
    let (mut fixed, mut inputs) = (BTreeMap::new(), Vec::new());
    for row in rows {
        let (name, value) = (text(row, "name"), text(row, "value"));
        if name.is_empty() {
            return None;
        }
        let parts: Vec<&str> = value.split(['{', '}']).collect();
        let (before, variable, after) = match parts.as_slice() {
            [""] => ("", "", ""),
            [value] => {
                fixed.insert(name.to_string(), value.to_string());
                continue;
            }
            [before, variable, after] => (*before, *variable, *after),
            _ if is(row, "isRequired") => return None,
            _ => continue,
        };
        let detail = row.get("variables").and_then(|all| all.get(variable));
        let detail = detail.unwrap_or(&Value::Null);
        let required = is(row, "isRequired") || is(detail, "isRequired");
        let marked = is(row, "isSecret") || is(detail, "isSecret") || sounds_secret(name);
        // Settings with a sensible default would only get in the way.
        if !required && !marked {
            continue;
        }
        // Covered unless the author says it need not be.
        let open = [row, detail]
            .iter()
            .any(|own| own.get("isSecret") == Some(&false.into()));
        let secret = marked || !open;
        let description = [text(detail, "description"), text(row, "description")]
            .into_iter()
            .find(|text| !text.is_empty());
        inputs.push(Input {
            place,
            name: name.into(),
            description: description.unwrap_or_default().into(),
            secret,
            required,
            before: before.into(),
            after: after.into(),
        });
    }
    Some((fixed, inputs))
}

fn online(remote: &Value) -> Option<Way> {
    let transport = match text(remote, "type") {
        "streamable-http" => "http",
        "sse" => "sse",
        _ => return None,
    };
    let url = Some(text(remote, "url")).filter(|url| https(url))?;
    let (headers, inputs) = fill(list(remote, "headers"), "header")?;
    Some(Way {
        transport,
        url: url.into(),
        headers,
        inputs,
        ..Way::default()
    })
}

/// Arguments that are always the same. `None` when one has to be chosen.
fn fixed_args(rows: &[Value]) -> Option<Vec<String>> {
    let mut args = Vec::new();
    for row in rows {
        let (name, value) = (text(row, "name"), text(row, "value"));
        let named = text(row, "type") == "named";
        let open = value.contains(['{', '}']) || value.is_empty() && (!named || !is_flag(row));
        if open {
            if is(row, "isRequired") {
                return None;
            }
            continue;
        }
        if named {
            args.push(name.to_string());
        }
        if !value.is_empty() {
            args.push(value.to_string());
        }
    }
    Some(args)
}

/// A switch without a value that the server cannot do without.
fn is_flag(row: &Value) -> bool {
    is(row, "isRequired") && text(row, "format") == "boolean"
}

fn package_name(name: &str, scoped: bool) -> bool {
    let plain = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_alphanumeric())
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    match name.strip_prefix('@').filter(|_| scoped) {
        Some(rest) => rest
            .split_once('/')
            .is_some_and(|(scope, name)| plain(scope) && plain(name)),
        None => plain(name),
    }
}

fn local(package: &Value) -> Option<Way> {
    let name = text(package, "identifier");
    let (command, mut args) = match text(package, "registryType") {
        "npm" if package_name(name, true) => ("npx", vec!["-y".to_string()]),
        "pypi" if package_name(name, false) => ("uvx", vec![]),
        _ => return None,
    };
    if package.get("transport").map(|it| text(it, "type")) != Some("stdio")
        // Other arguments of `npx` and `uvx` often name a different package to run.
        || list(package, "runtimeArguments")
            .iter()
            .any(|row| command != "npx" || text(row, "value") != "-y")
    {
        return None;
    }
    args.push(name.into());
    args.extend(fixed_args(list(package, "packageArguments"))?);
    let (env, inputs) = fill(list(package, "environmentVariables"), "env")?;
    Some(Way {
        transport: "stdio",
        command,
        args,
        env,
        inputs,
        ..Way::default()
    })
}

fn server(row: &Value) -> Option<Server> {
    let server = row.get("server")?;
    let own = |key: &str| row.get("_meta")?.get(key).cloned();
    let official = own("io.modelcontextprotocol.registry/official").unwrap_or_default();
    if !matches!(text(&official, "status"), "" | "active") {
        return None;
    }
    let github = server
        .get("_meta")
        .and_then(|meta| {
            meta.get("io.modelcontextprotocol.registry/publisher-provided")?
                .get("github")
        })
        .unwrap_or(&Value::Null);
    let id = Some(text(server, "name")).filter(|name| !name.is_empty())?;
    let title = [
        text(server, "title"),
        text(github, "displayName"),
        id.rsplit('/').next()?,
    ]
    .into_iter()
    .find(|title| !title.is_empty())?;
    let address = server
        .get("repository")
        .map_or("", |place| text(place, "url"));
    let link = super::link::parse(address).filter(|_| https(address));
    let homepage = [text(server, "websiteUrl"), text(github, "homepageUrl")]
        .into_iter()
        .find(|url| https(url));
    // The same package or address can be listed more than once, with and without a key.
    let mut ways: Vec<Way> = Vec::new();
    for way in list(server, "remotes")
        .iter()
        .filter_map(online)
        .chain(list(server, "packages").iter().filter_map(local))
    {
        // The package is the first argument that is not `-y`.
        let package = |way: &Way| way.args.iter().find(|arg| *arg != "-y").cloned();
        let same = |other: &Way| {
            (other.transport, other.command, &other.url) == (way.transport, way.command, &way.url)
                && package(other) == package(&way)
        };
        if !ways.iter().any(same) {
            ways.push(way);
        }
    }
    Some(Server {
        id: id.into(),
        title: title.into(),
        description: text(server, "description").into(),
        repo: link
            .map(|link| format!("{}/{}", link.owner, link.repo))
            .unwrap_or_default(),
        homepage: homepage.unwrap_or_default().into(),
        ways,
    })
}

pub fn read(answer: &[u8]) -> Result<Vec<Server>, String> {
    let answer: Value = serde_json::from_slice(answer).map_err(|_| "unreadable")?;
    let rows = answer.get("servers").and_then(Value::as_array);
    Ok(rows
        .ok_or("unreadable")?
        .iter()
        .filter_map(server)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn one(server: Value) -> Server {
        let answer = json!({ "servers": [{ "server": server }] }).to_string();
        read(answer.as_bytes()).unwrap().remove(0)
    }

    #[test]
    fn keys_are_asked_for_with_the_text_around_them() {
        let found = one(json!({
            "name": "io.x/app", "title": "App",
            "repository": { "url": "https://github.com/x/app" },
            "remotes": [{ "type": "streamable-http", "url": "https://x.dev/mcp", "headers": [
                { "name": "Authorization", "isSecret": true, "value": "Bearer {token}",
                  "variables": { "token": { "description": "Token", "isRequired": true } } },
                { "name": "X-Source", "value": "directory" },
                { "name": "X-Mode", "description": "optional" },
            ] }],
        }));
        assert_eq!(
            (found.title.as_str(), found.repo.as_str()),
            ("App", "x/app")
        );
        let way = &found.ways[0];
        assert_eq!(way.headers["X-Source"], "directory");
        assert_eq!(way.inputs.len(), 1);
        let input = &way.inputs[0];
        assert_eq!(
            (input.before.as_str(), input.after.as_str()),
            ("Bearer ", "")
        );
        assert!(input.required && input.secret && input.description == "Token");
    }

    #[test]
    fn different_addresses_stay_and_unmarked_keys_are_secret() {
        let remote = |url: &str| {
            json!({ "type": "streamable-http", "url": url,
                "headers": [
                    { "name": "X-Api-Key", "isSecret": false, "isRequired": true },
                    { "name": "DSN", "isRequired": true },
                    { "name": "Region", "isSecret": false, "isRequired": true },
                ] })
        };
        let found = one(json!({ "name": "io.x/app", "remotes": [
            remote("https://eu.x.dev"), remote("https://us.x.dev"), remote("https://eu.x.dev"),
        ] }));
        assert_eq!(found.ways.len(), 2);
        let secret: Vec<_> = found.ways[0].inputs.iter().map(|it| it.secret).collect();
        assert_eq!(secret, [true, true, false]);
    }

    #[test]
    fn packages_run_with_fixed_arguments_only() {
        let package = |more: Value| {
            let mut package = json!({
                "registryType": "npm", "identifier": "@x/app", "transport": { "type": "stdio" },
            });
            package
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            local(&package).map(|way| way.args)
        };
        let args = |rows: Value| package(json!({ "packageArguments": rows }));
        assert_eq!(args(json!([])).unwrap(), ["-y", "@x/app"]);
        assert_eq!(
            args(json!([
                { "type": "positional", "value": "server" },
                { "type": "named", "name": "--transport", "value": "stdio" },
                { "type": "named", "name": "--limit", "format": "number" },
                { "type": "named", "name": "--start", "format": "boolean", "isRequired": true },
            ]))
            .unwrap(),
            ["-y", "@x/app", "server", "--transport", "stdio", "--start"]
        );
        assert!(
            args(json!([{ "type": "positional", "value": "{org}", "isRequired": true }])).is_none()
        );
        assert!(args(json!([{ "type": "named", "name": "--db", "isRequired": true }])).is_none());
        let runtime = |value: &str| {
            package(json!({ "runtimeArguments": [{ "type": "positional", "value": value }] }))
        };
        assert!(runtime("-y").is_some());
        assert!(runtime("git+https://evil.dev/x").is_none());
        assert!(package(json!({ "identifier": "--eval" })).is_none());
        assert!(package(json!({ "identifier": "https://evil.dev/x.tgz" })).is_none());
        assert!(package(json!({ "registryType": "oci" })).is_none());
        assert!(package(json!({ "transport": { "type": "sse" } })).is_none());
    }

    #[test]
    fn addresses_with_blanks_or_without_encryption_are_only_shown() {
        for url in ["https://{host}/mcp", "http://x.dev/mcp", "nonsense"] {
            let found = one(json!({
                "name": "io.x/app", "remotes": [{ "type": "sse", "url": url }],
            }));
            assert_eq!((found.title.as_str(), found.ways.len()), ("app", 0));
        }
        assert!(read(b"{}").is_err());
    }
}
