//! The AgentSkillsPro registry (`type = "agentskillspro"`).
//!
//! AgentSkillsPro (`https://api.agentskillspro.com`, or a self-hosted copy of
//! the API) is searched and installed from directly; there is no index to
//! download:
//!
//! - search: `GET {url}/v1/marketplace/search?q=&limit=` → listings
//! - lookup: `GET {url}/v1/skills/{slug}` → one listing (404 if absent or
//!   private to another workspace)
//! - install: `GET {url}/v1/skills/{slug}/download?version=` →
//!   `{slug, version, bundle_url, sha256, signature?, key_id?}`, then the
//!   `.tar.zst` bundle from `bundle_url` (a short-lived presigned URL on the
//!   object store; registry credentials are never sent there).
//!
//! # What an install verifies
//!
//! The same policy as the `asp` CLI, so a skill installs under the same
//! guarantees whichever client fetched it:
//!
//! - the response names the requested slug and a version, and carries a
//!   sha256; without a digest nothing can be verified and the install is
//!   refused;
//! - if the API publishes signing keys (`/.well-known/asp-pubkey.json`), the
//!   download must carry a valid Ed25519 signature over
//!   `asp-bundle-v1\n{slug}\n{version}\n{sha256}` from one of them; there is no
//!   override. An API that publishes no keys installs as "unsigned";
//! - the bundle's sha256 matches;
//! - unpacking accepts only regular files and directories at safe relative
//!   paths, within size and entry limits.
//!
//! The package manager then scans the unpacked skill like any other download
//! before moving it into place.

use std::io::{Read, Write};
use std::path::{Component, Path};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::pkgmgr::SkillEntry;

/// Domain tag of every signed bundle record (matches the API and `asp`).
const BUNDLE_DOMAIN: &str = "asp-bundle-v1";

/// Most bytes downloaded for one bundle (compressed).
const MAX_COMPRESSED: u64 = 64 * 1024 * 1024;
/// Most bytes of tar after decompression.
const MAX_EXPANDED: u64 = 256 * 1024 * 1024;
/// Most entries in one bundle.
const MAX_ENTRIES: usize = 10_000;
/// Most bytes in one file.
const MAX_ENTRY: u64 = 64 * 1024 * 1024;

/// Results asked for per search (the API's maximum).
const SEARCH_LIMIT: usize = 100;

/// One marketplace listing, as `/v1/marketplace/search` and `/v1/skills/{slug}`
/// return it. Only the fields kungfu uses.
#[derive(Debug, Deserialize)]
struct Listing {
    slug: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    version: String,
    #[serde(default)]
    price_cents: i64,
    #[serde(default)]
    verified: bool,
    #[serde(default)]
    vertical: String,
    #[serde(default)]
    category: String,
}

impl Listing {
    fn into_entry(self, registry: &str) -> SkillEntry {
        let description = if self.description.is_empty() {
            self.name.clone()
        } else {
            self.description
        };
        SkillEntry {
            name: self.slug,
            version: self.version,
            description,
            author: None,
            license: None,
            checksum: String::new(),
            download_url: String::new(),
            downloads: 0,
            published_at: String::new(),
            tags: {
                let mut tags: Vec<String> = [self.vertical, self.category]
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect();
                tags.dedup();
                tags
            },
            dependencies: vec![],
            verified: self.verified,
            verified_at: None,
            verified_by: self.verified.then(|| "AgentSkillsPro".to_string()),
            source_registry: Some(registry.to_string()),
            source_repo: None,
            price_cents: Some(self.price_cents),
        }
    }
}

/// The download endpoint's answer.
#[derive(Debug, Deserialize)]
struct Download {
    slug: Option<String>,
    version: Option<String>,
    bundle_url: String,
    sha256: Option<String>,
    signature: Option<String>,
    key_id: Option<String>,
}

/// One key from `/.well-known/asp-pubkey.json`.
#[derive(Debug, Deserialize)]
struct PublishedKey {
    key_id: String,
    #[serde(default)]
    alg: Option<String>,
    public_key: String,
}

#[derive(Debug, Deserialize)]
struct KeyDocument {
    #[serde(default)]
    keys: Vec<PublishedKey>,
}

/// How a downloaded bundle was authenticated.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// Signed by the API key `key_id`.
    Signed { key_id: String },
    /// The API publishes no signing keys; checked against its sha256 only.
    Unsigned,
}

/// A connection to one AgentSkillsPro registry.
pub struct Client<'a> {
    pub http: &'a reqwest::Client,
    /// Registry name in kungfu's config.
    pub registry: &'a str,
    /// API base URL, e.g. `https://api.agentskillspro.com`.
    pub base: &'a str,
    /// `Authorization` header value, if a key is configured.
    pub auth: Option<String>,
}

impl Client<'_> {
    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base.trim_end_matches('/'), path)
    }

    fn get(&self, url: &str) -> reqwest::RequestBuilder {
        let req = self.http.get(url).header("Accept", "application/json");
        match &self.auth {
            Some(auth) => req.header("Authorization", auth),
            None => req,
        }
    }

    /// A rejected key is its own error, so it is not mistaken for "not found".
    fn key_rejected(&self, status: reqwest::StatusCode) -> Option<Error> {
        matches!(
            status,
            reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN
        )
        .then(|| {
            Error::Validation(format!(
                "registry '{}' rejected the API key ({}): check ASP_API_KEY or \
                 `kungfu auth api-key {}`",
                self.registry, status, self.registry
            ))
        })
    }

    async fn send(&self, url: &str) -> Result<reqwest::Response> {
        self.get(url).send().await.map_err(|e| {
            Error::Http(format!(
                "registry '{}': cannot reach {}: {}",
                self.registry, self.base, e
            ))
        })
    }

    /// Search the marketplace. `verified_only` keeps listings with the
    /// AgentSkillsPro Verified seal.
    pub async fn search(&self, query: &str, verified_only: bool) -> Result<Vec<SkillEntry>> {
        let mut url = reqwest::Url::parse(&self.url("/v1/marketplace/search"))
            .map_err(|e| Error::Config(format!("registry '{}': bad URL: {}", self.registry, e)))?;
        url.query_pairs_mut()
            .append_pair("q", query)
            .append_pair("limit", &SEARCH_LIMIT.to_string());
        if verified_only {
            url.query_pairs_mut().append_pair("verified", "true");
        }
        let resp = self.send(url.as_str()).await?;
        let status = resp.status();
        if let Some(e) = self.key_rejected(status) {
            return Err(e);
        }
        if !status.is_success() {
            return Err(Error::Http(format!(
                "registry '{}': search returned {}",
                self.registry, status
            )));
        }
        let listings: Vec<Listing> = resp.json().await.map_err(|e| {
            Error::Http(format!(
                "registry '{}': unexpected search response (is {} an AgentSkillsPro API?): {}",
                self.registry, self.base, e
            ))
        })?;
        Ok(listings
            .into_iter()
            .filter(|l| !verified_only || l.verified)
            .map(|l| l.into_entry(self.registry))
            .collect())
    }

    /// Look up one skill by slug. `None` if it does not exist (or is private
    /// to another workspace, which the API reports the same way).
    pub async fn get_skill(&self, slug: &str) -> Result<Option<SkillEntry>> {
        if !valid_slug(slug) {
            return Ok(None);
        }
        let resp = self.send(&self.url(&format!("/v1/skills/{slug}"))).await?;
        match resp.status() {
            s if s.is_success() => {
                let listing: Listing = resp.json().await.map_err(|e| {
                    Error::Http(format!(
                        "registry '{}': unexpected response for {}: {}",
                        self.registry, slug, e
                    ))
                })?;
                Ok(Some(listing.into_entry(self.registry)))
            }
            reqwest::StatusCode::NOT_FOUND => Ok(None),
            s if self.key_rejected(s).is_some() => Err(self.key_rejected(s).unwrap()),
            s => Err(Error::Http(format!(
                "registry '{}': looking up {} returned {}",
                self.registry, slug, s
            ))),
        }
    }

    /// Download and verify the bundle for `slug` at `version`. Returns the
    /// compressed bundle and how it was authenticated.
    pub async fn fetch_bundle(&self, slug: &str, version: &str) -> Result<(Vec<u8>, Verdict)> {
        if !valid_slug(slug) {
            return Err(Error::SkillNotFound(slug.to_string()));
        }
        let mut url = reqwest::Url::parse(&self.url(&format!("/v1/skills/{slug}/download")))
            .map_err(|e| Error::Config(format!("registry '{}': bad URL: {}", self.registry, e)))?;
        url.query_pairs_mut().append_pair("version", version);
        let resp = self.send(url.as_str()).await?;
        let download: Download = match resp.status() {
            s if s.is_success() => resp.json().await.map_err(|e| {
                Error::Http(format!(
                    "registry '{}': unexpected download response for {}: {}",
                    self.registry, slug, e
                ))
            })?,
            reqwest::StatusCode::PAYMENT_REQUIRED => {
                return Err(Error::Validation(format!(
                    "{slug} is a paid skill. Buy it on AgentSkillsPro, then give kungfu the \
                     workspace's API key (ASP_API_KEY, or `kungfu auth api-key {}`)",
                    self.registry
                )))
            }
            s if self.key_rejected(s).is_some() => return Err(self.key_rejected(s).unwrap()),
            reqwest::StatusCode::NOT_FOUND => {
                return Err(Error::SkillNotFound(format!("{slug}@{version}")))
            }
            reqwest::StatusCode::NOT_IMPLEMENTED => {
                return Err(Error::Http(format!(
                    "registry '{}' has no bundle storage configured, so it cannot serve downloads",
                    self.registry
                )))
            }
            s => {
                return Err(Error::Http(format!(
                    "registry '{}': download of {} returned {}",
                    self.registry, slug, s
                )))
            }
        };

        // What the bytes must turn out to be, settled before fetching them.
        if download.slug.as_deref().is_some_and(|s| s != slug) {
            return Err(Error::Validation(format!(
                "registry '{}' answered with a download for a different skill; refusing it",
                self.registry
            )));
        }
        let served = download
            .version
            .clone()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| {
                Error::Validation(format!(
                    "registry '{}' did not say which version of {} it is serving; refusing it",
                    self.registry, slug
                ))
            })?;
        if served.trim_start_matches('v') != version.trim_start_matches('v') {
            return Err(Error::Validation(format!(
                "asked for {slug} {version} but registry '{}' served {served}; refusing it",
                self.registry
            )));
        }
        let expected = download
            .sha256
            .as_deref()
            .map(str::to_ascii_lowercase)
            .ok_or_else(|| {
                Error::Validation(format!(
                    "{slug} has no published checksum, so the download cannot be verified; \
                     refusing to install it"
                ))
            })?;
        if !is_sha256_hex(&expected) {
            return Err(Error::Validation(format!(
                "{slug}'s published checksum is not a sha256; refusing to install it"
            )));
        }

        let keys = self.signing_keys().await?;
        let verdict = check_signature(
            &keys,
            slug,
            &served,
            &expected,
            download.signature.as_deref(),
            download.key_id.as_deref(),
        )
        .map_err(|e| Error::Validation(format!("refusing to install {slug}: {e}")))?;

        // The bundle URL is presigned on the object store: no credentials.
        let bundle = fetch_capped(self.http, &download.bundle_url).await?;
        let actual = hex::encode(Sha256::digest(&bundle));
        if actual != expected {
            return Err(Error::Validation(format!(
                "checksum mismatch for {slug} {served}: expected {expected}, got {actual}"
            )));
        }
        Ok((bundle, verdict))
    }

    /// The API's published signing keys (empty when it does not sign).
    async fn signing_keys(&self) -> Result<Vec<PublishedKey>> {
        let resp = self.send(&self.url("/.well-known/asp-pubkey.json")).await?;
        match resp.status() {
            s if s.is_success() => {
                let doc: KeyDocument = resp.json().await.map_err(|e| {
                    Error::Validation(format!(
                        "registry '{}': unreadable signing key document: {}",
                        self.registry, e
                    ))
                })?;
                Ok(doc.keys)
            }
            // An API too old to publish keys does not sign.
            reqwest::StatusCode::NOT_FOUND => Ok(vec![]),
            s => Err(Error::Http(format!(
                "registry '{}': signing keys returned {}",
                self.registry, s
            ))),
        }
    }
}

/// `POST /v1/auth/device/start`: where to approve a sign-in.
#[derive(Debug, Deserialize)]
pub struct DeviceStart {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    #[serde(default = "default_interval")]
    pub interval: u64,
    #[serde(default = "default_expiry")]
    pub expires_in: u64,
}

fn default_interval() -> u64 {
    5
}

fn default_expiry() -> u64 {
    600
}

/// An approved sign-in: a workspace API key (`aspk_...`).
#[derive(Debug, Deserialize)]
pub struct DeviceGrant {
    pub token: String,
    pub workspace_id: String,
}

/// Sign in with the device flow (RFC 8628): `show` is told where the user
/// approves the sign-in, then this polls at the server's pace until it is
/// approved, denied or expires.
pub async fn device_login(
    http: &reqwest::Client,
    base: &str,
    show: impl FnOnce(&DeviceStart),
) -> Result<DeviceGrant> {
    let base = base.trim_end_matches('/');
    let resp = http
        .post(format!("{base}/v1/auth/device/start"))
        .send()
        .await
        .map_err(|e| Error::Http(format!("cannot reach {base}: {e}")))?;
    match resp.status() {
        s if s.is_success() => {}
        reqwest::StatusCode::TOO_MANY_REQUESTS => {
            return Err(Error::Http(
                "too many sign-in attempts from this address; try again later".into(),
            ))
        }
        reqwest::StatusCode::NOT_FOUND => {
            return Err(Error::Http(format!(
                "{base} has no sign-in endpoint; is it an AgentSkillsPro API?"
            )))
        }
        s => {
            return Err(Error::Http(format!(
                "{base} refused to start a sign-in ({s})"
            )))
        }
    }
    let start: DeviceStart = resp
        .json()
        .await
        .map_err(|e| Error::Http(format!("unexpected sign-in response from {base}: {e}")))?;
    show(&start);

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(start.expires_in);
    let mut interval = std::time::Duration::from_secs(start.interval.max(1));
    loop {
        if std::time::Instant::now() >= deadline {
            return Err(Error::Validation(
                "the sign-in expired before it was approved; run `kungfu login` again".into(),
            ));
        }
        tokio::time::sleep(interval).await;
        let resp = http
            .post(format!("{base}/v1/auth/device/poll"))
            .json(&serde_json::json!({ "device_code": start.device_code }))
            .send()
            .await
            .map_err(|e| Error::Http(format!("lost contact with {base}: {e}")))?;
        match resp.status().as_u16() {
            200 => {
                return resp
                    .json()
                    .await
                    .map_err(|e| Error::Http(format!("unexpected sign-in grant: {e}")))
            }
            // Still waiting for the user.
            428 => {}
            // Polling too fast: back off as RFC 8628 says.
            429 => interval += std::time::Duration::from_secs(5),
            403 => {
                return Err(Error::Validation(
                    "the sign-in was denied in the browser".into(),
                ))
            }
            410 => {
                return Err(Error::Validation(
                    "the sign-in expired before it was approved; run `kungfu login` again".into(),
                ))
            }
            s => {
                return Err(Error::Http(format!(
                    "unexpected {s} from {base} while waiting for approval"
                )))
            }
        }
    }
}

/// Slugs are lowercase letters, digits and dashes; anything else is not a
/// marketplace skill (and must not reach a URL path).
fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 128
        && slug.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_' || b == b'.'
        })
        && !slug.starts_with('.')
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The bytes a bundle signature covers.
fn bundle_message(slug: &str, version: &str, sha256: &str) -> Vec<u8> {
    format!(
        "{BUNDLE_DOMAIN}\n{slug}\n{version}\n{}",
        sha256.to_ascii_lowercase()
    )
    .into_bytes()
}

/// Apply the signature policy: an API that publishes keys must sign every
/// bundle with one of them; one that publishes none is unsigned.
fn check_signature(
    keys: &[PublishedKey],
    slug: &str,
    version: &str,
    sha256: &str,
    signature: Option<&str>,
    key_id: Option<&str>,
) -> std::result::Result<Verdict, String> {
    if keys.is_empty() {
        return Ok(Verdict::Unsigned);
    }
    let signature = signature.ok_or("the registry signs bundles but this download is unsigned")?;
    let key_id = key_id.ok_or("the signature does not name its key")?;
    let key = keys
        .iter()
        .find(|k| k.key_id == key_id)
        .ok_or_else(|| format!("signed with key {key_id}, which the registry does not publish"))?;
    if key
        .alg
        .as_deref()
        .is_some_and(|a| !a.eq_ignore_ascii_case("ed25519"))
    {
        return Err(format!("key {key_id} is not an Ed25519 key"));
    }
    let public: [u8; 32] = B64
        .decode(key.public_key.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| format!("key {key_id} is not a valid Ed25519 public key"))?;
    let public = VerifyingKey::from_bytes(&public)
        .map_err(|_| format!("key {key_id} is not a valid Ed25519 public key"))?;
    let sig: [u8; 64] = B64
        .decode(signature.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or("the signature is not a valid Ed25519 signature")?;
    public
        .verify_strict(
            &bundle_message(slug, version, sha256),
            &Signature::from_bytes(&sig),
        )
        .map_err(|_| "the bundle signature does not verify".to_string())?;
    Ok(Verdict::Signed {
        key_id: key_id.to_string(),
    })
}

/// GET `url` without credentials, refusing more than [`MAX_COMPRESSED`] bytes.
async fn fetch_capped(http: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    let parsed = reqwest::Url::parse(url)
        .map_err(|e| Error::Validation(format!("the registry gave an invalid bundle URL: {e}")))?;
    if !matches!(parsed.scheme(), "https" | "http") {
        return Err(Error::Validation(
            "the registry gave a bundle URL that is not http(s)".into(),
        ));
    }
    let mut resp = http
        .get(parsed)
        .send()
        .await
        .map_err(|e| Error::Http(format!("bundle download failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(Error::Http(format!(
            "bundle download returned {} (presigned URLs expire after a few minutes; retry)",
            resp.status()
        )));
    }
    if resp.content_length().is_some_and(|n| n > MAX_COMPRESSED) {
        return Err(Error::Validation(format!(
            "the bundle is larger than {} MiB",
            MAX_COMPRESSED / 1024 / 1024
        )));
    }
    let mut body = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| Error::Http(format!("bundle download failed: {e}")))?
    {
        body.extend_from_slice(&chunk);
        if body.len() as u64 > MAX_COMPRESSED {
            return Err(Error::Validation(format!(
                "the bundle is larger than {} MiB",
                MAX_COMPRESSED / 1024 / 1024
            )));
        }
    }
    Ok(body)
}

/// A reader that fails once more than `remaining` bytes have been read.
struct Capped<R> {
    inner: R,
    remaining: u64,
}

impl<R: Read> Read for Capped<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        if n as u64 > self.remaining {
            return Err(std::io::Error::other(format!(
                "the bundle expands to more than {} MiB",
                MAX_EXPANDED / 1024 / 1024
            )));
        }
        self.remaining -= n as u64;
        Ok(n)
    }
}

/// A bundle path as safe relative components: no `..`, no absolute or
/// Windows-prefixed paths, no empty or `.` components, no backslashes.
fn safe_components(raw: &str) -> std::result::Result<Vec<String>, String> {
    let trimmed = raw.trim_start_matches("./");
    if trimmed.is_empty() || trimmed.contains('\\') || trimmed.contains('\0') {
        return Err(format!("unsafe path {raw:?}"));
    }
    let mut parts = Vec::new();
    for c in Path::new(trimmed).components() {
        match c {
            Component::Normal(p) => {
                let p = p.to_str().ok_or_else(|| format!("unsafe path {raw:?}"))?;
                // Windows drive-relative names (`C:x`) and device-ish names.
                if p.contains(':') {
                    return Err(format!("unsafe path {raw:?}"));
                }
                parts.push(p.to_string());
            }
            Component::CurDir => {}
            _ => return Err(format!("unsafe path {raw:?}")),
        }
    }
    if parts.is_empty() {
        return Err(format!("unsafe path {raw:?}"));
    }
    Ok(parts)
}

/// Unpack a `.tar.zst` bundle into the empty directory `into`. Only regular
/// files and directories are accepted; the caller removes `into` on error.
pub fn unpack(compressed: &[u8], into: &Path) -> Result<()> {
    let bad = |m: String| Error::Validation(format!("bundle rejected: {m}"));
    let decoder = zstd::stream::read::Decoder::new(compressed)
        .map_err(|e| bad(format!("not a zstd stream: {e}")))?;
    let mut archive = tar::Archive::new(Capped {
        inner: decoder,
        remaining: MAX_EXPANDED,
    });
    let entries = archive
        .entries()
        .map_err(|e| bad(format!("not a tar archive: {e}")))?;

    let mut count = 0usize;
    for entry in entries {
        let mut entry = entry.map_err(|e| bad(format!("unreadable archive: {e}")))?;
        count += 1;
        if count > MAX_ENTRIES {
            return Err(bad(format!("more than {MAX_ENTRIES} entries")));
        }
        let kind = entry.header().entry_type();
        // A pax global header describes the archive, not a file.
        if kind == tar::EntryType::XGlobalHeader {
            continue;
        }
        let raw = String::from_utf8(entry.path_bytes().into_owned())
            .map_err(|_| bad("a path that is not UTF-8".into()))?;
        let is_dir = kind == tar::EntryType::Directory;
        let is_file = matches!(kind, tar::EntryType::Regular | tar::EntryType::Continuous);
        if !is_dir && !is_file {
            return Err(bad(format!(
                "{raw:?} is a {kind:?} entry; bundles may contain only regular files and directories"
            )));
        }
        let rel = if is_dir {
            raw.strip_suffix('/').unwrap_or(&raw)
        } else {
            &raw
        };
        let parts = safe_components(rel).map_err(bad)?;
        let dest = parts.iter().fold(into.to_path_buf(), |p, c| p.join(c));
        if is_dir {
            std::fs::create_dir_all(&dest)?;
            continue;
        }
        if entry.header().size().unwrap_or(u64::MAX) > MAX_ENTRY {
            return Err(bad(format!(
                "{rel} is larger than {} MiB",
                MAX_ENTRY / 1024 / 1024
            )));
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let executable = entry.header().mode().unwrap_or(0o644) & 0o111 != 0;
        let mut out = create_new(&dest, executable)
            .map_err(|e| bad(format!("cannot write {rel} (a duplicate entry?): {e}")))?;
        let copied = std::io::copy(&mut (&mut entry).take(MAX_ENTRY + 1), &mut out)
            .map_err(|e| bad(format!("{rel}: {e}")))?;
        if copied > MAX_ENTRY {
            return Err(bad(format!(
                "{rel} is larger than {} MiB",
                MAX_ENTRY / 1024 / 1024
            )));
        }
        out.flush()?;
    }
    if count == 0 {
        return Err(bad("the archive is empty".into()));
    }
    Ok(())
}

fn create_new(path: &Path, executable: bool) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(if executable { 0o755 } else { 0o644 });
    }
    #[cfg(not(unix))]
    let _ = executable;
    options.open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn key(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    fn published(id: &str, k: &SigningKey) -> PublishedKey {
        PublishedKey {
            key_id: id.into(),
            alg: Some("ed25519".into()),
            public_key: B64.encode(k.verifying_key().to_bytes()),
        }
    }

    fn sign(k: &SigningKey, slug: &str, version: &str, sha: &str) -> String {
        B64.encode(k.sign(&bundle_message(slug, version, sha)).to_bytes())
    }

    const SHA: &str = "abababababababababababababababababababababababababababababababab";

    #[test]
    fn message_matches_the_api() {
        assert_eq!(
            bundle_message("contract-review", "1.4.0", &SHA.to_uppercase()),
            format!("asp-bundle-v1\ncontract-review\n1.4.0\n{SHA}").into_bytes()
        );
    }

    #[test]
    fn signature_policy() {
        let k = key(7);
        let keys = vec![published("k1", &k)];
        let good = sign(&k, "a", "1.0.0", SHA);
        assert_eq!(
            check_signature(&keys, "a", "1.0.0", SHA, Some(&good), Some("k1")),
            Ok(Verdict::Signed {
                key_id: "k1".into()
            })
        );
        // Bound to slug, version and digest.
        assert!(check_signature(&keys, "b", "1.0.0", SHA, Some(&good), Some("k1")).is_err());
        assert!(check_signature(&keys, "a", "1.0.1", SHA, Some(&good), Some("k1")).is_err());
        let other_sha = "cd".repeat(32);
        assert!(check_signature(&keys, "a", "1.0.0", &other_sha, Some(&good), Some("k1")).is_err());
        // A signing registry must sign, with a key it publishes.
        assert!(check_signature(&keys, "a", "1.0.0", SHA, None, None).is_err());
        assert!(check_signature(&keys, "a", "1.0.0", SHA, Some(&good), Some("k2")).is_err());
        let forged = sign(&key(8), "a", "1.0.0", SHA);
        assert!(check_signature(&keys, "a", "1.0.0", SHA, Some(&forged), Some("k1")).is_err());
        // No published keys: unsigned, whatever the download says.
        assert_eq!(
            check_signature(&[], "a", "1.0.0", SHA, None, None),
            Ok(Verdict::Unsigned)
        );
    }

    fn tar_zst(build: impl FnOnce(&mut tar::Builder<Vec<u8>>)) -> Vec<u8> {
        let mut b = tar::Builder::new(Vec::new());
        build(&mut b);
        zstd::stream::encode_all(&b.into_inner().unwrap()[..], 3).unwrap()
    }

    fn file(b: &mut tar::Builder<Vec<u8>>, path: &str, body: &[u8], mode: u32) {
        let mut h = tar::Header::new_gnu();
        h.set_size(body.len() as u64);
        h.set_mode(mode);
        h.set_entry_type(tar::EntryType::Regular);
        // Bypass tar's own path checks so hostile paths can be built.
        h.as_old_mut().name[..path.len()].copy_from_slice(path.as_bytes());
        h.set_cksum();
        b.append(&h, body).unwrap();
    }

    #[test]
    fn unpacks_files_and_modes() {
        let bundle = tar_zst(|b| {
            file(b, "SKILL.md", b"---\nname: a\n---\n", 0o644);
            file(b, "./scripts/run.sh", b"echo hi\n", 0o755);
        });
        let dir = tempfile::tempdir().unwrap();
        unpack(&bundle, dir.path()).unwrap();
        assert!(dir.path().join("SKILL.md").is_file());
        let script = dir.path().join("scripts/run.sh");
        assert_eq!(std::fs::read(&script).unwrap(), b"echo hi\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&script).unwrap().permissions().mode() & 0o777,
                0o755
            );
        }
    }

    #[test]
    fn rejects_unsafe_entries() {
        for path in [
            "../evil",
            "/etc/evil",
            "a/../../evil",
            "C:evil",
            "a\\..\\evil",
        ] {
            let bundle = tar_zst(|b| file(b, path, b"x", 0o644));
            let dir = tempfile::tempdir().unwrap();
            assert!(unpack(&bundle, dir.path()).is_err(), "{path} was accepted");
        }
        // Symlinks and hard links are refused.
        for kind in [tar::EntryType::Symlink, tar::EntryType::Link] {
            let bundle = tar_zst(|b| {
                let mut h = tar::Header::new_gnu();
                h.set_entry_type(kind);
                h.set_size(0);
                b.append_link(&mut h, "link", "/etc/passwd").unwrap();
            });
            let dir = tempfile::tempdir().unwrap();
            assert!(
                unpack(&bundle, dir.path()).is_err(),
                "{kind:?} was accepted"
            );
        }
        // A duplicate entry fails instead of overwriting.
        let bundle = tar_zst(|b| {
            file(b, "SKILL.md", b"one", 0o644);
            file(b, "SKILL.md", b"two", 0o644);
        });
        let dir = tempfile::tempdir().unwrap();
        assert!(unpack(&bundle, dir.path()).is_err());
        // Not zstd at all.
        assert!(unpack(
            b"PK\x03\x04 not a bundle",
            tempfile::tempdir().unwrap().path()
        )
        .is_err());
    }

    #[test]
    fn slugs() {
        assert!(valid_slug("contract-review"));
        assert!(!valid_slug("../x"));
        assert!(!valid_slug("a/b"));
        assert!(!valid_slug("A"));
        assert!(!valid_slug(""));
    }
}
