//! Match the offered version, platform and release asset before displaying or installing an update.
use super::{ChannelInfo, Update};
use semver::Version;
use sha2::{Digest, Sha256};

pub(super) fn id(channel: &str, update: &Update) -> String {
    fingerprint(
        channel,
        &update.version,
        update.download_url.as_str(),
        &update.signature,
    )
}

fn fingerprint(channel: &str, version: &str, url: &str, signature: &str) -> String {
    let mut hash = Sha256::new();
    for value in [channel, version, url, signature] {
        hash.update(value.as_bytes());
        hash.update([0]);
    }
    format!("{:x}", hash.finalize())
}

pub(super) fn accepts(channel: &str, version: &str) -> bool {
    let Ok(parsed) = Version::parse(version) else {
        return false;
    };
    if !parsed.build.is_empty() {
        return false;
    }
    match channel {
        "stable" => parsed.pre.is_empty(),
        "test" => parsed
            .pre
            .as_str()
            .strip_prefix("test.")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())),
        _ => false,
    }
}

pub(super) fn eligible(
    channel: &ChannelInfo,
    update: &Update,
    current: &str,
) -> Result<bool, String> {
    let version = Version::parse(&update.version).map_err(|_| "Invalid update version")?;
    if !accepts(&channel.channel, &update.version) || update.current_version != current {
        return Err("Unexpected update channel or version".into());
    }
    #[cfg(target_os = "macos")]
    {
        let platform = format!("darwin-{}", std::env::consts::ARCH);
        let entry = &update.raw_json["platforms"][&platform];
        if entry["url"].as_str() != Some(update.download_url.as_str())
            || entry["signature"].as_str() != Some(update.signature.as_str())
            || update.signature.trim().is_empty()
            || update.raw_json["version"].as_str() != Some(update.version.as_str())
            || !matches_asset(channel, update.download_url.as_str())
        {
            return Err("Unexpected update source or platform".into());
        }
    }
    Ok(version > Version::parse(current).map_err(|_| "Invalid application version")?)
}

#[cfg(target_os = "macos")]
fn matches_asset(channel: &ChannelInfo, url: &str) -> bool {
    let Some(root) = channel
        .source
        .as_deref()
        .and_then(|s| s.strip_suffix("latest.json"))
    else {
        return false;
    };
    let asset = match channel.channel.as_str() {
        "stable" => "Modus.app.tar.gz",
        "test" => "Modus-Preview.app.tar.gz",
        _ => return false,
    };
    url.strip_prefix(root) == Some(asset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_versions_by_edition() {
        assert!(accepts("stable", "1.2.3"));
        assert!(accepts("test", "1.2.3-test.10"));
        assert!(Version::parse("1.2.3-test.10").unwrap() > Version::parse("1.2.3-test.9").unwrap());
        for v in [
            "1.2.3",
            "1.2.3-test",
            "1.2.3-test.1.1",
            "1.2.3-test.01",
            "1.2.3-dev.2",
            "1.2.3-test.1+other",
            "",
        ] {
            assert!(!accepts("test", v));
        }
        assert!(!accepts("stable", "1.2.3-test.2"));
        assert!(!accepts("disabled", "1.2.3"));
    }

    #[test]
    fn consent_is_bound_to_the_exact_offer() {
        let old = fingerprint("test", "1.0.0-test.1", "a", "A");
        for changed in [
            fingerprint("test", "1.0.0-test.2", "a", "A"),
            fingerprint("test", "1.0.0-test.1", "a", "B"),
            fingerprint("test", "1.0.0-test.1", "b", "A"),
            fingerprint("stable", "1.0.0-test.1", "a", "A"),
        ] {
            assert_ne!(old, changed);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn exact_asset_location_is_channel_specific() {
        use super::super::{channel_info, RuntimeUpdateChannel as Channel};
        let stable = channel_info(Channel::Stable);
        let test = channel_info(Channel::Test);
        let release = "https://github.com/leon4z/Modus/releases/latest/download/Modus.app.tar.gz";
        let preview =
            "https://github.com/leon4z/Modus/releases/download/modus-test/Modus-Preview.app.tar.gz";
        assert!(matches_asset(&test, preview) && matches_asset(&stable, release));
        assert!(!matches_asset(&stable, preview) && !matches_asset(&test, release));
        assert!(!matches_asset(&test, &format!("{preview}?other")));
        assert!(!matches_asset(
            &test,
            &preview.replace("Modus-Preview", "Modus")
        ));
    }
}
