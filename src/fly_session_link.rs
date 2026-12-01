// Adapted from Fly Island v3.0.8, MIT. See THIRD_PARTY_NOTICES.txt.
use std::{env, fs::{self,File}, io::{Read,Seek,SeekFrom}, path::{Path,PathBuf}};
use serde_json::Value;
const MAX_SESSION_FILE_BYTES:u64=1024*1024;
const TAIL_BYTES:u64=64*1024;
pub(super) const EDITORS: &[(&str, &str, &str)] = &[
    ("code", "vscode", ".vscode"),
    ("code - insiders", "vscode-insiders", ".vscode-insiders"),
    ("cursor", "cursor", ".cursor"),
    ("windsurf", "windsurf", ".windsurf"),
    ("vscodium", "vscodium", ".vscode-oss"),
    ("trae", "trae", ".trae"),
    ("kiro", "kiro", ".kiro"),
];

pub(super) fn claude_desktop_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(roaming) = env::var_os("APPDATA").map(PathBuf::from) {
        roots.push(roaming.join("Claude"));
    }
    if let Some(local) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        roots.extend(dir_entries(&local.join("Claude-Data")));
        roots.extend(
            dir_entries(&local.join("Packages"))
                .into_iter()
                .filter(|package| package.file_name().is_some_and(|name| name.to_string_lossy().starts_with("Claude_")))
                .map(|package| package.join("LocalCache").join("Roaming").join("Claude")),
        );
    }
    roots
}

fn dir_entries(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).map(|entries| entries.flatten().map(|entry| entry.path()).collect()).unwrap_or_default()
}

pub(super) fn desktop_session_id(root: &Path, cli_session_id: &str) -> Option<String> {
    let mut best: Option<(i64, String)> = None;
    for account in dir_entries(&root.join("claude-code-sessions")) {
        for org in dir_entries(&account) {
            for path in dir_entries(&org) {
                let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
                if !name.starts_with("local_") || !name.ends_with(".json") {
                    continue;
                }
                let Some(session) = read_json(&path) else { continue };
                let matches = ["cliSessionId", "lastAssistantCliSessionId"]
                    .iter()
                    .any(|key| session[*key].as_str() == Some(cli_session_id));
                let local_id = session["sessionId"].as_str().filter(|id| is_desktop_session_id(id));
                if let (true, false, Some(local_id)) = (matches, session["isArchived"] == true, local_id) {
                    let active = session["lastActivityAt"].as_i64().unwrap_or(0);
                    if best.as_ref().is_none_or(|(best_active, _)| active > *best_active) {
                        best = Some((active, local_id.to_string()));
                    }
                }
            }
        }
    }
    best.map(|(_, id)| id)
}

fn is_desktop_session_id(id: &str) -> bool {
    id.strip_prefix("local_")
        .is_some_and(|rest| (1..=64).contains(&rest.len()) && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

fn read_json(path: &Path) -> Option<Value> {
    let mut text = String::new();
    File::open(path).ok()?.take(MAX_SESSION_FILE_BYTES).read_to_string(&mut text).ok()?;
    serde_json::from_str(&text).ok()
}

pub(super) fn claude_entrypoint(claude_dir: &Path, session_id: &str) -> Option<String> {
    let file_name = format!("{session_id}.jsonl");
    let path = dir_entries(&claude_dir.join("projects"))
        .into_iter()
        .map(|project| project.join(&file_name))
        .find(|path| path.is_file())?;
    let mut file = File::open(path).ok()?;
    let start = file.metadata().ok()?.len().saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    String::from_utf8_lossy(&bytes).lines().rev().find_map(|line| {
        if !line.contains("\"entrypoint\"") {
            return None;
        }
        serde_json::from_str::<Value>(line).ok()?["entrypoint"].as_str().map(str::to_string)
    })
}

pub(super) fn extension_installed_with(extensions_dir: &Path, extension_id: &str) -> bool {
    let obsolete = fs::read_to_string(extensions_dir.join(".obsolete"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .unwrap_or(Value::Null);
    let prefix = format!("{}-", extension_id.to_lowercase());
    let Ok(entries) = fs::read_dir(extensions_dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_string();
        let is_version = name
            .to_lowercase()
            .strip_prefix(&prefix)
            .is_some_and(|version| version.starts_with(|c: char| c.is_ascii_digit()));
        is_version && entry.path().is_dir() && obsolete[&name] != true
    })
}

pub(super) fn is_session_id(id: &str) -> bool {
    (1..=128).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}
