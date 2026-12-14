use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{io::{Cursor, Read}, path::Path, process::Command};

const REPO: &str = "repos/Amaze-Games7/MittTrack";
const LIMIT: usize = 128 * 1024 * 1024;

fn api(endpoint: &str) -> Result<Vec<u8>, String> {
    let gh = ["/usr/local/bin/gh", "/opt/homebrew/bin/gh", "/usr/bin/gh"]
        .into_iter().find(|p| Path::new(p).is_file())
        .ok_or("Install GitHub CLI from cli.github.com, then run gh auth login in Terminal.")?;
    let out = Command::new(gh)
        .args(["api", "--hostname", "github.com", &format!("{REPO}/{endpoint}")])
        .env("GH_PROMPT_DISABLED", "1").env("GH_NO_UPDATE_NOTIFIER","1")
        .stdin(std::process::Stdio::null())
        .output().map_err(|_| "Could not start GitHub CLI.")?;
    if !out.status.success() {
        return Err("GitHub request failed. Check your connection and run gh auth status for the account with MittTrack access.".into());
    }
    Ok(out.stdout)
}

fn json(endpoint: &str) -> Result<Value,String> {
    serde_json::from_slice(&api(endpoint)?).map_err(|_| "Invalid GitHub response.".into())
}

#[derive(serde::Serialize)]
pub struct Build {
    id: u64,
    number: u64,
    sha: String,
    digest: String,
}

fn latest() -> Result<Build,String> {
    let runs = json("actions/workflows/mitttrack-ipa.yml/runs?branch=main&status=success&per_page=20")?;
    let run = runs["workflow_runs"].as_array().and_then(|rows| rows.iter().find(|r|
        r["head_branch"] == "main" && r["conclusion"] == "success"
        && matches!(r["event"].as_str(),Some("push" | "workflow_dispatch"))
        && r["head_repository"]["full_name"] == "Amaze-Games7/MittTrack"
    )).ok_or("No successful main build found.")?;
    let run_id = run["id"].as_u64().ok_or("Missing run ID")?;
    let data = json(&format!("actions/runs/{run_id}/artifacts"))?;
    let a = data["artifacts"].as_array().and_then(|rows| rows.iter().find(|a|
        a["name"] == "MittTrack-device" && a["expired"] == false
        && a["workflow_run"]["head_sha"] == run["head_sha"]
    )).ok_or("Build expired or unavailable. Run Build MittTrack IPA on GitHub again.")?;
    if a["size_in_bytes"].as_u64().unwrap_or(u64::MAX) > LIMIT as u64 {
        return Err("Build exceeds 128 MB.".into());
    }
    Ok(Build {
        id: a["id"].as_u64().ok_or("Missing artifact ID")?,
        number: run["run_number"].as_u64().ok_or("Missing run number")?,
        sha: run["head_sha"].as_str().ok_or("Missing commit")?.into(),
        digest: a["digest"].as_str().ok_or("Missing artifact checksum")?.into(),
    })
}

#[tauri::command]
pub async fn latest_mitttrack() -> Result<Build,String> {
    tauri::async_runtime::spawn_blocking(latest).await.map_err(|_| "Build check stopped")?
}

fn unpack(bytes: Vec<u8>, digest: &str) -> Result<Vec<u8>,String> {
    let hash: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if digest != format!("sha256:{hash}") { return Err("GitHub checksum mismatch.".into()); }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "Invalid archive")?;
    if zip.len() != 1 { return Err("Unexpected archive contents".into()); }
    let mut ipa = Vec::new();
    zip.by_name("MittTrack.ipa").map_err(|_| "Missing MittTrack.ipa")?
        .take(LIMIT as u64 + 1).read_to_end(&mut ipa).map_err(|_| "Incomplete IPA")?;
    if ipa.is_empty() || ipa.len() > LIMIT { return Err("Invalid IPA size".into()); }
    Ok(ipa)
}

pub async fn download(id: u64) -> Result<Vec<u8>,String> {
    tauri::async_runtime::spawn_blocking(move || {
        let b = latest()?;
        if b.id != id { return Err("Build changed. Check for updates again.".into()); }
        unpack(api(&format!("actions/artifacts/{id}/zip"))?, &b.digest)
    }).await.map_err(|_| "Download stopped")?
}

#[test]
fn rejects_modified_download() {
    assert!(unpack(vec![1,2], "sha256:wrong").unwrap_err().contains("checksum"));
}
