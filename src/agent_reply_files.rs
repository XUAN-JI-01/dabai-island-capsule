use super::{event, Observation};
use crate::agent_bridge::{Agent, Stage};
use crate::agent_reply::{from_record, timestamp};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};

const DAY: i64 = 86_400_000;
#[derive(Default)]
pub(super) struct Transcripts {
    directory: Option<PathBuf>,
    discovered: i64,
    files: Vec<PathBuf>,
    positions: HashMap<PathBuf, (u64, u64, Option<SystemTime>)>,
}
impl Transcripts {
    pub(super) fn read(
        &mut self,
        root: &Path,
        agent: Agent,
        now: i64,
        notify: bool,
        out: &mut Vec<Observation>,
    ) {
        let dir = root.join("projects");
        if self.directory.as_deref() != Some(&dir) || now.saturating_sub(self.discovered) >= 6_000 {
            self.directory = Some(dir.clone());
            self.discovered = now;
            let mut found = Vec::new();
            for group in fs::read_dir(&dir).into_iter().flatten().flatten() {
                if !group
                    .file_type()
                    .is_ok_and(|k| k.is_dir() && !k.is_symlink())
                {
                    continue;
                }
                for entry in fs::read_dir(group.path()).into_iter().flatten().flatten() {
                    let path = entry.path();
                    if path.extension().is_none_or(|e| e != "jsonl")
                        || !entry
                            .file_type()
                            .is_ok_and(|k| k.is_file() && !k.is_symlink())
                    {
                        continue;
                    }
                    let Ok(modified) = entry.metadata().and_then(|v| v.modified()) else {
                        continue;
                    };
                    if now.saturating_sub(
                        chrono::DateTime::<chrono::Utc>::from(modified).timestamp_millis(),
                    ) <= DAY
                    {
                        found.push((modified, path));
                    }
                }
            }
            found.sort_unstable_by(|a, b| b.0.cmp(&a.0));
            self.files = found.into_iter().take(48).map(|(_, p)| p).collect();
            let keep: HashSet<_> = self.files.iter().collect();
            self.positions.retain(|path, _| keep.contains(path));
        }
        for path in &self.files {
            let Ok(meta) = fs::metadata(path) else {
                continue;
            };
            let size = meta.len();
            let modified = meta.modified().ok();
            let prior = self.positions.get(path).copied();
            if prior.is_some_and(|(_, len, mt)| len == size && mt == modified) {
                continue;
            }
            let offset = prior
                .filter(|(_, len, _)| *len < size)
                .map_or(0, |(n, _, _)| n);
            let from = offset.max(size.saturating_sub(768 * 1024));
            let Ok(mut file) = fs::File::open(path) else {
                continue;
            };
            if file.seek(SeekFrom::Start(from)).is_err() {
                continue;
            }
            let mut bytes = Vec::new();
            if file.take(size - from).read_to_end(&mut bytes).is_err() {
                continue;
            }
            let end = bytes.iter().rposition(|&c| c == b'\n').map_or(0, |n| n + 1);
            let skip = if from > offset {
                bytes[..end]
                    .iter()
                    .position(|&c| c == b'\n')
                    .map_or(end, |n| n + 1)
            } else {
                0
            };
            self.positions
                .insert(path.clone(), (from + end as u64, size, modified));
            let mut batch = Vec::new();
            let mut origin=crate::agent_conversation::Origin::default();
            for line in bytes[skip..end].split(|&c| c == b'\n') {
                if origin.title.is_empty()&&line.windows(6).any(|s|s==b"\"user\""){
                    if let Ok(text)=std::str::from_utf8(line){origin.set_transcript_prompt(text);}
                }
                if !line.windows(9).any(|s| s == b"assistant") {
                    continue;
                }
                let Ok(r) = serde_json::from_slice::<serde_json::Value>(line) else {
                    continue;
                };
                let Some(reply) = from_record(agent, &r) else {
                    continue;
                };
                let Some(at) = timestamp(&r) else { continue };
                if now.saturating_sub(at) > DAY {
                    continue;
                }
                let id = r["sessionId"]
                    .as_str()
                    .or_else(|| path.file_stem()?.to_str())
                    .unwrap_or("");
                if id.is_empty() || id.len() > 180 {
                    continue;
                }
                let mut item = event(agent, id, r["cwd"].as_str().unwrap_or(""), Stage::Complete);
                item.origin.merge(&origin);
                if let Some(host)=r["entrypoint"].as_str(){item.origin.host=host.chars().take(64).collect();}
                item.reply = Some(reply);
                batch.push(Observation {
                    event: item,
                    at,
                    notify: notify && now.abs_diff(at) < 120_000,
                });
            }
            // Restore recent turns silently; do not replay old popups on startup.
            if !notify {
                let skip=batch.len().saturating_sub(12);out.extend(batch.into_iter().skip(skip));
            } else {
                out.extend(batch);
            }
        }
    }
}
