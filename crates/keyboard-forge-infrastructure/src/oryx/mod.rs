//! Oryx (ZSA's online configurator): layouts over GraphQL and sign-in.
//!
//! Endpoints: GraphQL at `https://oryx.zsa.io/graphql`
//! (`getLayout(hashId, revisionId, geometry)`), sign-in at
//! `https://oryx.zsa.io/authenticate/auth_phrase_challenge` with
//! `{"phrase": "..."}`.
//!
//! HTTP goes through the system `curl` (this keeps the app free of a TLS
//! stack written in C). Layouts are saved per revision and read from disk
//! first.

pub mod mapping;

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use keyboard_forge_application::ports::{
    Account, LayoutError, LayoutRequest, LayoutSource, OryxAuth, PortError, PortResult,
};
use keyboard_forge_domain::Layout;
use serde_json::{json, Value};

pub const ORYX_URL: &str = "https://oryx.zsa.io";
/// Fallback server retried when the main one fails.
pub const ORYX_STAGING_URL: &str = "https://staging.oryx.zsa.io";

const GET_LAYOUT: &str = r#"query getLayout($hashId: String!, $revisionId: String!, $geometry: String) {
  layout(hashId: $hashId, geometry: $geometry, revisionId: $revisionId) {
    privacy geometry hashId title
    revision {
      createdAt hashId model title
      layers { builtIn hashId keys position title color }
      qmkVersion config swatch combos { keyIndices layerIdx name trigger }
    }
  }
}"#;

pub struct OryxClient {
    base_url: String,
    cache_dir: Option<PathBuf>,
}

impl OryxClient {
    pub fn new(cache_dir: Option<PathBuf>) -> Self {
        Self { base_url: ORYX_URL.to_string(), cache_dir }
    }

    fn cache_path(&self, revision_id: &str) -> Option<PathBuf> {
        let safe: String = revision_id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        if safe.is_empty() {
            return None;
        }
        Some(self.cache_dir.as_ref()?.join(format!("{safe}.json")))
    }

    pub fn read_cache(&self, revision_id: &str) -> Option<Layout> {
        let text = fs::read_to_string(self.cache_path(revision_id)?).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        // Saved by the older query (no `qmkVersion`): ask Oryx again.
        if value["revision"]["qmkVersion"].is_null() {
            return None;
        }
        mapping::layout_from_json(&value).ok()
    }

    fn write_cache(&self, revision_id: &str, layout_json: &Value) {
        if let Some(path) = self.cache_path(revision_id) {
            if let Some(dir) = path.parent() {
                let _ = fs::create_dir_all(dir);
            }
            let _ = fs::write(path, layout_json.to_string());
        }
    }
}

/// POST JSON with curl; returns (HTTP status, body).
pub(crate) fn post_json(url: &str, body: &Value, token: Option<&str>) -> Result<(u16, String), String> {
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "-m", "30", "-X", "POST", "-H", "Content-Type: application/json"]);
    if let Some(t) = token {
        // Bearer token, as Oryx expects.
        cmd.args(["-H", &format!("Authorization: bearer {t}")]);
    }
    cmd.args(["--data-binary", "@-", "-w", "\n%{http_code}", url]);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("couldn't run curl: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(body.to_string().as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if msg.is_empty() { "network error".into() } else { msg });
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, code) = text.rsplit_once('\n').unwrap_or((&text, "0"));
    Ok((code.trim().parse().unwrap_or(0), body.to_string()))
}

impl LayoutSource for OryxClient {
    /// Order: a
    /// revision never changes, so a saved copy is used first; otherwise ask
    /// Oryx, and when that fails for a reason other than a private layout,
    /// ask Oryx's staging server once. Successful answers are saved.
    fn fetch(&self, request: &LayoutRequest) -> Result<Layout, LayoutError> {
        if let Some(cached) = self.read_cache(&request.revision_id) {
            return Ok(cached);
        }
        match self.query(&self.base_url, request) {
            Err(LayoutError::Private) => Err(LayoutError::Private),
            Ok(found) => Ok(found),
            Err(first) => match self.query(ORYX_STAGING_URL, request) {
                Ok(found) => Ok(found),
                Err(LayoutError::Private) => Err(LayoutError::Private),
                Err(_) => Err(first),
            },
        }
    }
}

impl OryxClient {
    /// One `getLayout` query against a server; saves the answer on success.
    fn query(&self, base_url: &str, request: &LayoutRequest) -> Result<Layout, LayoutError> {
        let body = json!({
            "operationName": "getLayout",
            "query": GET_LAYOUT,
            "variables": {
                "hashId": request.layout_id,
                "revisionId": request.revision_id,
                "geometry": request.geometry,
            }
        });
        let url = format!("{base_url}/graphql");
        let (status, text) = post_json(&url, &body, request.auth_token.as_deref()).map_err(|e| {
            LayoutError::Other(format!("Unable to reach Oryx, are you connected to the internet? ({e})"))
        })?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|_| LayoutError::Other(format!("Unexpected answer from Oryx (HTTP {status})")))?;
        let errors = value["errors"].as_array().cloned().unwrap_or_default();
        // An error mentioning "PrivateLayout" means "sign in first".
        let private = errors.iter().any(|e| {
            let m = e["message"].as_str().unwrap_or("").to_ascii_lowercase();
            m.contains("privatelayout") || m.contains("private") || m.contains("unauthor")
        });
        let layout = &value["data"]["layout"];
        if layout.is_null() {
            if private || status == 401 || status == 403 {
                return Err(LayoutError::Private);
            }
            return Err(match errors.first() {
                None => LayoutError::NotFound,
                Some(e) => LayoutError::Other(e["message"].as_str().unwrap_or("Oryx error").to_string()),
            });
        }
        let parsed = mapping::layout_from_json(layout).map_err(LayoutError::Other)?;
        self.write_cache(&request.revision_id, layout);
        Ok(parsed)
    }
}

impl OryxAuth for OryxClient {
    fn sign_in(&self, phrase: &str) -> PortResult<Account> {
        let url = format!("{}/authenticate/auth_phrase_challenge", self.base_url);
        let (status, text) = post_json(&url, &json!({ "phrase": phrase }), None).map_err(PortError::new)?;
        if status != 200 {
            return Err(PortError::new("Authentication failed"));
        }
        let v: Value = serde_json::from_str(&text).map_err(|e| PortError::new(e.to_string()))?;
        let token = v["token"].as_str().unwrap_or_default().to_string();
        if token.is_empty() {
            return Err(PortError::new("Authentication failed"));
        }
        let username = v["user"]["name"].as_str().unwrap_or("you").to_string();
        Ok(Account { token, username })
    }
}
