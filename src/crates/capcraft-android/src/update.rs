// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Updates, as the app asks for them: is there a newer version, and get me
//! the APK this phone can install.
//!
//! The rules are [`prime_mcp::update`]'s - it compares version codes the way
//! the build stamps them, and picks the APK from the ABI digit. This module is
//! the bridge to Kotlin, and adds nothing to decide.
//!
//! Nothing here installs anything. Getting an APK onto the phone and handing
//! it to Android's installer is the app's, because only a screen can ask the
//! person, and an app that installs itself is an app that can break a project
//! mid-edit.

use crate::MobileError;

/// A published version the app could move to.
#[derive(uniffi::Record, Clone, Debug)]
pub struct Release {
    /// The tag, e.g. `v0.0.8-beta`.
    pub tag: String,
    /// The version name to show: `0.0.8-beta`.
    pub name: String,
    /// The version code, as Android compares builds.
    pub code: u32,
    /// The direct download of the APK for this phone.
    pub apk: String,
    /// The APK's size in bytes; 0 when the release did not say.
    pub size: u64,
    /// The release's own notes.
    pub notes: String,
}

impl From<prime_mcp::Release> for Release {
    fn from(release: prime_mcp::Release) -> Self {
        Self {
            tag: release.tag,
            name: release.name,
            code: release.code,
            apk: release.apk,
            size: release.size,
            notes: release.notes,
        }
    }
}

/// The ABI a version code was built for, from the digit the build put in it.
///
/// `None` for a build that packaged several ABIs (a `0` digit), where the app
/// has to say which library it actually loaded.
#[uniffi::export]
pub fn abi_of_version_code(code: u32) -> Option<String> {
    prime_mcp::update::abi_of(code).map(str::to_owned)
}

/// Asks the releases page whether there is a version newer than `current`.
///
/// Returns `None` when there is not, and also when the question could not be
/// asked: no network, a rate limit and no new release are the same answer to
/// a person opening the app.
#[uniffi::export]
pub fn check_update(current: u32, abi: String) -> Option<Release> {
    let abi = if abi.trim().is_empty() {
        "arm64-v8a".to_owned()
    } else {
        abi
    };
    prime_mcp::update::check(current, &abi).map(Release::from)
}

/// Downloads `url` to `path` and answers the path written.
///
/// Called with the app's cache folder, off the main thread: an APK is tens of
/// megabytes. `expected` is the size the release announced - 0 when it did not
/// - and a file that does not match is thrown away rather than handed to an
/// installer, where a cut-off download looks like a corrupt app.
///
/// Refuses with what went wrong, and leaves no partial file.
#[uniffi::export]
pub fn download_update(url: String, path: String, expected: u64) -> Result<String, MobileError> {
    if url.trim().is_empty() {
        return Err(MobileError::Failed("there is no download to fetch".to_owned()));
    }
    prime_mcp::update::download_sized(url.trim(), &path, expected).map_err(MobileError::Failed)
}

/// Something the maintainer wants everyone with the app to read.
#[derive(uniffi::Record, Clone, Debug)]
pub struct Notice {
    /// What makes this notice this notice: shown once per id.
    pub id: String,
    pub title: String,
    pub body: String,
    /// Where a tap goes; empty for a notice that is only words.
    pub url: String,
}

impl From<prime_mcp::Notice> for Notice {
    fn from(notice: prime_mcp::Notice) -> Self {
        Self {
            id: notice.id,
            title: notice.title,
            body: notice.body,
            url: notice.url,
        }
    }
}

/// The announcements in the repository, newest first.
///
/// Empty when the file cannot be read: an app that cannot reach a notice has
/// nothing to say, not something to report. Called off the main thread; the
/// reply is a few hundred bytes.
#[uniffi::export]
pub fn read_notices() -> Vec<Notice> {
    prime_mcp::update::notices()
        .into_iter()
        .map(Notice::from)
        .collect()
}
