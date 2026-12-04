// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Whether a newer version of the app has been published.
//!
//! The APKs are on GitHub Releases, and so is the answer to "is there a new
//! one": one request to `/releases/latest` says the tag and lists its assets.
//! No server of our own is involved, so this works for anyone with the app,
//! and it is the same source the download page points at.
//!
//! Two things here are decided by the app rather than the update: the version
//! code (the number Android compares, not the name) and which APK a phone can
//! install. Both are computed here, where they can be tested without a phone.
//!
//! The desktop app has its own updater, `concat-host::updates`: it reads a
//! per-release `manifest.json` with a SHA-256 per platform and puts the
//! package in place with the platform's installer. Neither half fits a phone.
//! The APK releases publish no manifest, and a phone installs by handing the
//! file to Android's installer, which checks the signature - an APK not
//! signed with the app's own key cannot replace it, so a tampered download is
//! refused there rather than by a digest from the same source that served it.
//! What this does check is that the file that arrived is the size the release
//! announced, which is the failure that actually happens: a download cut off.

use std::time::Duration;

use serde::Serialize;

/// Where the app is published.
pub const RELEASES: &str = "https://api.github.com/repos/saksham123107-pixel/PRIME-CRAFT/releases/latest";

/// The repository's owner/name, for the download links.
pub const REPOSITORY: &str = "saksham123107-pixel/PRIME-CRAFT";

/// The announcements, in the repository itself: a file the maintainer edits to
/// say something to everyone with the app.
///
/// A file rather than a server, because sending a notice then needs nothing but
/// a text edit in GitHub's web UI - no account to create, no key to keep, no
/// console to learn. The app reads it on opening, and a notice it has already
/// shown is not shown again.
pub const NOTICES: &str =
    "https://raw.githubusercontent.com/saksham123107-pixel/PRIME-CRAFT/main/notices.json";

/// The longest notice the app will show. A file is not a screen: without a
/// limit, one careless paste makes a notification nobody can dismiss.
const NOTICE_LIMIT: usize = 280;

/// The version code Android compares, from a version name.
///
/// This is `app/build.gradle.kts`'s own arithmetic, restated because the check
/// happens on the phone: `0.0.8-beta` is `801`, `0.1.0` is `100199`. An APK's
/// version code also carries its ABI in the last digit, so the ABI is added
/// separately by [`apk_name`]'s caller rather than here.
pub fn version_code(name: &str) -> Option<u32> {
    let name = name.trim();
    let name = name.strip_prefix('v').unwrap_or(name);
    // Split off a pre-release (`-beta`, `-beta.2`) before reading the numbers.
    let (release, pre) = match name.find('-') {
        Some(at) => (&name[..at], Some(&name[at + 1..])),
        None => (name, None),
    };
    let mut parts = release.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    let patch: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || minor >= 100 || patch >= 100 {
        return None;
    }
    // A pre-release's number: `-beta` is 1, `-beta.2` is 2; a plain release
    // is 99, so every pre-release of a version sorts below it.
    let pre = match pre {
        None => 99,
        Some(tail) => {
            let number = tail.rsplit('.').next().unwrap_or_default();
            number.parse::<u32>().ok().filter(|n| (1..=98).contains(n)).unwrap_or(1)
        }
    };
    Some(((major * 100 + minor) * 100 + patch) * 100 + pre)
}

/// The ABI this app was built for, from the version code Android reports.
///
/// One-ABI builds put the ABI in the last digit (armeabi-v7a 1, arm64-v8a 2,
/// x86_64 3) and a multi-ABI build puts 0. So the digit says which of the two
/// published APKs this phone must have - installing the other one fails.
pub fn abi_of(version_code: u32) -> Option<&'static str> {
    match version_code % 10 {
        1 => Some("armeabi-v7a"),
        2 => Some("arm64-v8a"),
        3 => Some("x86_64"),
        _ => None,
    }
}

/// The APK for `tag` and `abi`, as the release names it.
pub fn apk_name(tag: &str, abi: &str) -> String {
    format!("prime-craft-{tag}-{abi}.apk")
}

/// A published version, as the app needs to know it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    /// The tag, e.g. `v0.0.8-beta`.
    pub tag: String,
    /// The version name the app would show, e.g. `0.0.8-beta`.
    pub name: String,
    /// The version code, to compare with what the app is running.
    pub code: u32,
    /// The direct download of the APK for this phone's ABI.
    pub apk: String,
    /// How big that APK is, in bytes; 0 when the release did not say.
    pub size: u64,
    /// The release's own notes, as published.
    pub notes: String,
}

/// Reads the latest release, and says whether it is newer than [`current`].
///
/// Returns `None` when the published version is not newer - or when it cannot
/// be read as a version at all, which is a release naming problem and not
/// something to put in front of a person as an update.
pub fn newer(published: &str, current: u32, abi: &str) -> Option<Release> {
    let tag = published.trim();
    let name = tag.strip_prefix('v').unwrap_or(tag).to_owned();
    let base = version_code(&name)?;
    // The APK's own code: the base times ten, plus the ABI digit, exactly as
    // the build stamps it.
    let digit = match abi {
        "armeabi-v7a" => 1,
        "arm64-v8a" => 2,
        "x86_64" => 3,
        _ => 0,
    };
    let code = base * 10 + digit;
    // Compare the posted code with what this phone runs. A newer base means a
    // newer app; the ABI digit is shared, so it cannot make an older build
    // look newer.
    if base * 10 + digit <= current {
        return None;
    }
    Some(Release {
        tag: tag.to_owned(),
        apk: format!("https://github.com/{REPOSITORY}/releases/download/{tag}/{}", apk_name(tag, abi)),
        name,
        code,
        size: 0,
        notes: String::new(),
    })
}

/// What `/releases/latest` answered, as far as the app uses it.
pub fn read_reply(body: &str, current: u32, abi: &str) -> Option<Release> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let tag = value.get("tag_name")?.as_str()?;
    let mut release = newer(tag, current, abi)?;
    // The asset list is the authority on the file's name and size: the link is
    // built from the tag, but the size comes from what was actually uploaded.
    if let Some(assets) = value.get("assets").and_then(serde_json::Value::as_array) {
        let wanted = apk_name(&release.tag, abi);
        for asset in assets {
            if asset.get("name").and_then(serde_json::Value::as_str) == Some(wanted.as_str()) {
                if let Some(url) = asset.get("browser_download_url").and_then(serde_json::Value::as_str) {
                    release.apk = url.to_owned();
                }
                release.size = asset
                    .get("size")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0);
                break;
            }
        }
    }
    release.notes = value
        .get("body")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    Some(release)
}

/// Asks GitHub what the latest release is. `None` means "nothing newer", which
/// covers no network, a rate limit and an unpublished version alike: an update
/// check that cannot answer must never stop the app from opening.
pub fn check(current: u32, abi: &str) -> Option<Release> {
    let reply = ureq::get(RELEASES)
        .timeout(Duration::from_secs(15))
        // GitHub asks for a User-Agent, and answers 403 without one.
        .set("User-Agent", "PRIME-CRAFT")
        .set("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    let body = reply.into_string().ok()?;
    read_reply(&body, current, abi)
}

/// Downloads `url` to `path`, whole, and answers the path written.
///
/// Written to a `.part` file first and renamed into place, so a download that
/// stops halfway never leaves a truncated APK where an installer could find
/// it. Streamed rather than held in memory: the APK is 90 MB, and a phone
/// taking that as one buffer is a phone taking it in the app's heap.
pub fn download(url: &str, path: &str) -> Result<String, String> {
    download_sized(url, path, 0)
}

/// [`download`], checking the result is `expected` bytes when the release said
/// how big it is. A download cut off at 60 of 93 MB is a file Android refuses
/// in a way that reads as a corrupt app rather than a failed download.
pub fn download_sized(url: &str, path: &str, expected: u64) -> Result<String, String> {
    let target = std::path::Path::new(path);
    let staging = target.with_extension("apk.part");
    let reply = ureq::get(url)
        .timeout(Duration::from_secs(600))
        .set("User-Agent", "PRIME-CRAFT")
        // GitHub redirects an asset to blob storage; ureq follows that.
        .call()
        .map_err(|error| format!("the download could not start: {error}"))?;
    let mut reader = reply.into_reader();
    let mut file = std::fs::File::create(&staging)
        .map_err(|error| format!("could not write {}: {error}", staging.display()))?;
    let copied = std::io::copy(&mut reader, &mut file)
        .map_err(|error| format!("the download stopped: {error}"))?;
    // An empty file is a redirect or a proxy page, not an APK.
    if copied < 1024 {
        let _ = std::fs::remove_file(&staging);
        return Err("the download was empty".to_owned());
    }
    if expected > 0 && copied != expected {
        let _ = std::fs::remove_file(&staging);
        return Err(format!(
            "the download was {copied} bytes, not the {expected} the release announced - get it again"
        ));
    }
    file.sync_all()
        .map_err(|error| format!("could not finish writing the file: {error}"))?;
    std::fs::rename(&staging, target)
        .map_err(|error| format!("could not put the download in place: {error}"))?;
    Ok(path.to_owned())
}

/// One announcement, as the app shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    /// What makes this notice this notice: shown once per id, never twice.
    pub id: String,
    pub title: String,
    pub body: String,
    /// Where a tap goes; empty for a notice that is only words.
    pub url: String,
}

/// The notices in `text`, newest first, ready to show.
///
/// Anything malformed is dropped rather than guessed at: a notice is not worth
/// showing half-read, and the file is edited by hand, so a stray comma is a
/// mistake to skip, not to crash on. An id is required - a notice with no id
/// can never be marked as seen and would appear on every open.
pub fn read_notices(text: &str) -> Vec<Notice> {
    let value: serde_json::Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };
    let Some(list) = value.get("notices").and_then(serde_json::Value::as_array) else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    let mut notices = Vec::new();
    for entry in list {
        let text_of = |key: &str| {
            entry
                .get(key)
                .and_then(serde_json::Value::as_str)
                .map(|s| s.trim().to_owned())
                .unwrap_or_default()
        };
        let (id, title, body) = (text_of("id"), text_of("title"), text_of("body"));
        if id.is_empty() || seen.contains(&id) {
            continue;
        }
        // A title with no words and a body with no words is nothing to show.
        if title.is_empty() && body.is_empty() {
            continue;
        }
        seen.insert(id.clone());
        notices.push(Notice {
            id,
            title: shorten(&title, 80),
            body: shorten(&body, NOTICE_LIMIT),
            url: text_of("url"),
        });
    }
    // The file is written newest first; that is the order to show them in.
    notices
}

/// `text` cut to `limit` characters on a word boundary, with an ellipsis when
/// anything was dropped.
fn shorten(text: &str, limit: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= limit {
        return text.to_owned();
    }
    let head: String = chars[..limit].iter().collect();
    let cut = match head.rfind(' ') {
        Some(at) if at > limit / 2 => &head[..at],
        _ => head.as_str(),
    };
    format!("{}…", cut.trim_end())
}

/// The notice to show, if any: the newest one this app has not shown yet.
///
/// `seen` is what the app has already shown, kept on the phone. Newest first
/// means the list's first unseen entry, so publishing several at once shows
/// the latest and leaves the rest for their own turn.
pub fn next_notice(notices: &[Notice], seen: &[String]) -> Option<Notice> {
    notices
        .iter()
        .find(|notice| !seen.iter().any(|id| id == &notice.id))
        .cloned()
}

/// Reads the notices file, or nothing when it cannot be read.
///
/// Same rule as the update check: no network, a missing file and a bad edit
/// are all "nothing to say", and the app opens as usual.
pub fn notices() -> Vec<Notice> {
    let body = ureq::get(NOTICES)
        .timeout(Duration::from_secs(15))
        .set("User-Agent", "PRIME-CRAFT")
        .call()
        .and_then(|reply| reply.into_string().map_err(Into::into))
        .ok();
    body.map(|text| read_notices(&text)).unwrap_or_default()
}
