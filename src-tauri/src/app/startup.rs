// Purpose: What the app and the command line both do before they look at any tool.

use crate::adapters::ToolRegistry;
use crate::platform::env;
use crate::platform::tool_catalog::availability;
use std::path::PathBuf;

/// Tools Modus has switched off stay off only when the policy is loaded first, so every way in comes through here.
pub(crate) fn open_registry(policy: Result<PathBuf, String>) -> ToolRegistry {
    availability::initialize(policy);
    let registry = ToolRegistry::new();
    registry.register_native_sources();
    registry
}

/// The app this program is in, and what it needs from there.
pub(crate) struct Edition {
    pub version: String,
    pub policy: Result<PathBuf, String>,
}

/// Follows links, because the command line is opened through one from outside the app.
pub(crate) fn edition() -> Result<Edition, String> {
    let program = std::env::current_exe()
        .and_then(|path| path.canonicalize())
        .map_err(|error| error.to_string())?;
    if cfg!(debug_assertions) {
        return Ok(Edition {
            version: env!("CARGO_PKG_VERSION").into(),
            policy: Ok(availability::source_resource()),
        });
    }
    let contents = program.ancestors().nth(2).ok_or("wrong_edition")?;
    let info = plist::Value::from_file(contents.join("Info.plist")).map_err(|_| "wrong_edition")?;
    let field = |name| {
        info.as_dictionary()
            .and_then(|info| info.get(name))
            .and_then(plist::Value::as_string)
    };
    if field("CFBundleIdentifier") != Some(env::runtime_shape().internal_identifier()) {
        return Err("wrong_edition".into());
    }
    Ok(Edition {
        version: field("CFBundleShortVersionString").ok_or("wrong_edition")?.into(),
        policy: Ok(contents.join("Resources").join(availability::RESOURCE_NAME)),
    })
}
