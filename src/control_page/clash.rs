//! Clash Verge's local Mihomo management API. Only trusted local core processes receive a request.
use super::{Mode, Proxy, Reading};
use crate::smtc::player_process::{image_path, pids_named};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::HANDLE,
    NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID, MIB_TCPROW_OWNER_PID,
        MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
    },
    Networking::WinSock::{AF_INET, AF_INET6},
    System::Pipes::{GetNamedPipeServerProcessId, PeekNamedPipe},
};

const LIMIT: usize = 512 * 1024;
const TIMEOUT: Duration = Duration::from_millis(900);
const PIPE_PREFIX: &str = r"\\.\pipe\";
#[derive(Default)]
struct Config {
    address: Option<SocketAddr>,
    pipe: Option<String>,
    secret: String,
}

impl Mode {
    fn wire(self) -> &'static str {
        match self {
            Self::Rule => "rule",
            Self::Global => "global",
            Self::Direct => "direct",
        }
    }
    fn decode(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "rule" => Some(Self::Rule),
            "global" => Some(Self::Global),
            "direct" => Some(Self::Direct),
            _ => None,
        }
    }
}
fn address(s: &str) -> Option<SocketAddr> {
    let (host, port) = s.rsplit_once(':')?;
    let port: u16 = port.parse().ok()?;
    if port == 0 {
        return None;
    }
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let ip = if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    } else {
        host.parse().ok()?
    };
    if ip.is_loopback() {
        return Some((ip, port).into());
    }
    ip.is_unspecified().then(|| {
        SocketAddr::new(
            if ip.is_ipv4() {
                Ipv4Addr::LOCALHOST.into()
            } else {
                Ipv6Addr::LOCALHOST.into()
            },
            port,
        )
    })
}
fn pipe_name(path: &str) -> Option<String> {
    let name = path.strip_prefix(PIPE_PREFIX)?;
    (!name.is_empty()
        && name.len() <= 160
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
        && name != "."
        && name != "..")
        .then(|| name.to_owned())
}
fn scalar(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.starts_with('"') {
        return serde_json::Deserializer::from_str(value)
            .into_iter::<String>()
            .next()?
            .ok();
    }
    if let Some(rest) = value.strip_prefix('\'') {
        let mut out = String::new();
        let mut chars = rest.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\'' {
                if chars.peek() != Some(&'\'') {
                    return Some(out);
                }
                chars.next();
            }
            out.push(c);
        }
        return None;
    }
    let clean = value.split_once(" #").map_or(value, |(v, _)| v).trim_end();
    Some(clean.into())
}
fn config(reader: impl BufRead) -> Config {
    let mut cfg = Config::default();
    for line in reader.lines().map_while(Result::ok) {
        let Some((key, raw)) = line.trim_start_matches('\u{feff}').split_once(':') else {
            continue;
        };
        // Match only root keys. Proxy/provider sections also contain names such as "secret".
        if !matches!(key, "external-controller" | "external-controller-pipe" | "secret") {
            continue;
        }
        let Some(s) = scalar(raw) else { continue };
        match key {
            "external-controller" => cfg.address = address(&s),
            "external-controller-pipe" => cfg.pipe = pipe_name(&s),
            "secret" if s.len() <= 512 && s.bytes().all(|c| (0x21..=0x7e).contains(&c)) => cfg.secret = s,
            _ => {}
        }
    }
    cfg
}
fn core_executable(path: &str) -> bool {
    let name = path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase();
    let Some(base) = name.strip_suffix(".exe") else {
        return false;
    };
    matches!(
        base,
        "mihomo" | "clash" | "clash-meta" | "clash-premium" | "verge-mihomo" | "verge-mihomo-alpha"
    ) || base.strip_prefix("verge-mihomo-").is_some_and(|suffix| {
        !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}
fn core_pid(pid: u32) -> bool {
    image_path(pid).is_some_and(|p| core_executable(&p))
}
fn running() -> Option<u32> {
    ["clash-verge.exe", "Clash Verge.exe"]
        .iter()
        .find_map(|exe| pids_named(exe).into_iter().next())
}
fn official_dirs(verge: u32) -> Vec<PathBuf> {
    let names = [
        "io.github.clash-verge-rev.clash-verge-rev",
        "io.github.zzzgydi.clash-verge",
    ];
    let mut dirs = Vec::new();
    if let Some(base) = std::env::var_os("APPDATA") {
        for name in names {
            dirs.push(Path::new(&base).join(name));
        }
    }
    if let Some(exe) = image_path(verge) {
        if let Some(parent) = Path::new(&exe).parent() {
            dirs.push(parent.join(".config"));
            dirs.push(parent.join("resources").join("config"));
        }
    }
    dirs
}
fn configs(verge: u32) -> Vec<Config> {
    let mut out = Vec::new();
    for dir in official_dirs(verge) {
        for filename in ["clash-verge.yaml", "config.yaml"] {
            if let Ok(file) = File::open(dir.join(filename)) {
                let cfg = config(BufReader::new(file.take(2 * 1024 * 1024)));
                if cfg.pipe.is_some() || cfg.address.is_some() {
                    out.push(cfg);
                }
            }
        }
    }
    out
}
/// GetExtendedTcpTable returns rows aligned after a DWORD count. Check every offset against
/// the returned length before reading; the table can change between the size query and fill.
fn tcp_owner(addr: SocketAddr) -> bool {
    let family = if addr.is_ipv4() { AF_INET } else { AF_INET6 };
    let mut size = 0u32;
    unsafe {
        GetExtendedTcpTable(
            None,
            &mut size,
            false,
            u32::from(family.0),
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        );
    }
    if !(4..=4 * 1024 * 1024).contains(&size) {
        return false;
    }
    let mut storage = vec![0u32; (size as usize).div_ceil(4)];
    let result = unsafe {
        GetExtendedTcpTable(
            Some(storage.as_mut_ptr().cast()),
            &mut size,
            false,
            u32::from(family.0),
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if result != 0 {
        return false;
    }
    let count = storage[0] as usize;
    let src = storage.as_ptr().cast::<u8>();
    let available = (size as usize).min(storage.len() * 4);
    let (offset, stride) = if addr.is_ipv4() {
        (
            std::mem::offset_of!(MIB_TCPTABLE_OWNER_PID, table),
            std::mem::size_of::<MIB_TCPROW_OWNER_PID>(),
        )
    } else {
        (
            std::mem::offset_of!(MIB_TCP6TABLE_OWNER_PID, table),
            std::mem::size_of::<MIB_TCP6ROW_OWNER_PID>(),
        )
    };
    if count > available.saturating_sub(offset) / stride {
        return false;
    }
    (0..count).any(|i| {
        let (ip, port, pid) = unsafe {
            let ptr = src.add(offset + i * stride);
            if addr.is_ipv4() {
                let r = ptr.cast::<MIB_TCPROW_OWNER_PID>().read_unaligned();
                (
                    IpAddr::from(Ipv4Addr::from(r.dwLocalAddr.to_ne_bytes())),
                    r.dwLocalPort,
                    r.dwOwningPid,
                )
            } else {
                let r = ptr.cast::<MIB_TCP6ROW_OWNER_PID>().read_unaligned();
                (
                    IpAddr::from(Ipv6Addr::from(r.ucLocalAddr)),
                    r.dwLocalPort,
                    r.dwOwningPid,
                )
            }
        };
        (ip == addr.ip() || ip.is_unspecified()) && u16::from_be(port as u16) == addr.port() && core_pid(pid)
    })
}

fn granted_pipe(name: &str) -> Option<File> {
    let path = format!("{PIPE_PREFIX}{name}");
    pipe_name(&path)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .security_qos_flags(0)
        .open(path)
        .ok()?;
    let mut pid = 0;
    unsafe { GetNamedPipeServerProcessId(HANDLE(file.as_raw_handle()), &mut pid) }.ok()?;
    core_pid(pid).then_some(file)
}
fn candidates() -> Vec<String> {
    let Ok(dir) = fs::read_dir(PIPE_PREFIX) else {
        return Vec::new();
    };
    dir.flatten()
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_owned();
            name.to_ascii_lowercase()
                .starts_with("verge-mihomo")
                .then_some(name)
        })
        .take(4)
        .collect()
}
fn request_bytes(secret: &str, set: Option<Mode>) -> Vec<u8> {
    let method = if set.is_some() { "PATCH" } else { "GET" };
    let mut req = format!(
        "{method} /configs HTTP/1.1\r\nHost: localhost\r\nAccept: application/json\r\nConnection: close\r\n"
    );
    if !secret.is_empty() {
        req.push_str("Authorization: Bearer ");
        req.push_str(secret);
        req.push_str("\r\n");
    }
    if let Some(mode) = set {
        let body = serde_json::json!({"mode":mode.wire()}).to_string();
        req.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ));
    } else {
        req.push_str("\r\n");
    }
    req.into_bytes()
}
fn chunks(mut input: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let end = input.windows(2).position(|s| s == b"\r\n")?;
        let hex = std::str::from_utf8(&input[..end]).ok()?.split(';').next()?;
        let size = usize::from_str_radix(hex.trim(), 16).ok()?;
        input = &input[end + 2..];
        if size == 0 {
            return input.starts_with(b"\r\n").then_some(out);
        }
        if size > LIMIT.saturating_sub(out.len()) || input.get(size..size.checked_add(2)?)? != b"\r\n" {
            return None;
        }
        out.extend_from_slice(&input[..size]);
        input = &input[size + 2..];
    }
}
fn response(raw: &[u8], eof: bool) -> Option<Vec<u8>> {
    let index = raw.windows(4).position(|s| s == b"\r\n\r\n")?;
    let mut header = std::str::from_utf8(&raw[..index]).ok()?.split("\r\n");
    let mut status = header.next()?.split_ascii_whitespace();
    if !status.next()?.starts_with("HTTP/") {
        return None;
    }
    let status: u16 = status.next()?.parse().ok()?;
    if !(200..300).contains(&status) {
        return None;
    }
    let body = &raw[index + 4..];
    if status == 204 {
        return Some(Vec::new());
    }
    let mut len = None;
    for line in header {
        let (k, v) = line.split_once(':')?;
        if k.eq_ignore_ascii_case("transfer-encoding") && v.trim().eq_ignore_ascii_case("chunked") {
            return chunks(body);
        }
        if k.eq_ignore_ascii_case("content-length") {
            len = Some(v.trim().parse::<usize>().ok()?);
        }
    }
    match len {
        Some(n) => Some(body.get(..n)?.to_vec()),
        None => eof.then(|| body.to_vec()),
    }
}
enum Transport {
    Tcp(SocketAddr),
    Pipe(String),
}
impl Transport {
    fn call(&self, secret: &str, set: Option<Mode>) -> Option<Vec<u8>> {
        let req = request_bytes(secret, set);
        let mut raw = Vec::new();
        let mut buf = [0u8; 8192];
        let start = Instant::now();
        match self {
            Self::Tcp(addr) => {
                let mut stream = TcpStream::connect_timeout(addr, TIMEOUT).ok()?;
                if !tcp_owner(*addr) {
                    return None;
                }
                stream.set_write_timeout(Some(TIMEOUT)).ok()?;
                stream.write_all(&req).ok()?;
                while raw.len() < LIMIT {
                    let remaining = TIMEOUT.checked_sub(start.elapsed())?;
                    stream.set_read_timeout(Some(remaining)).ok()?;
                    let len = stream.read(&mut buf).ok()?;
                    if len == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..len]);
                    if let Some(body) = response(&raw, false) {
                        return Some(body);
                    }
                }
            }
            Self::Pipe(name) => {
                let mut file = granted_pipe(name)?;
                file.write_all(&req).ok()?;
                while start.elapsed() < TIMEOUT && raw.len() < LIMIT {
                    let mut ready = 0;
                    if unsafe {
                        PeekNamedPipe(
                            HANDLE(file.as_raw_handle()),
                            None,
                            0,
                            None,
                            Some(&mut ready),
                            None,
                        )
                    }
                    .is_err()
                    {
                        break;
                    }
                    if ready == 0 {
                        std::thread::sleep(Duration::from_millis(12));
                        continue;
                    }
                    let available = (ready as usize).min(buf.len());
                    let len = file.read(&mut buf[..available]).ok()?;
                    if len == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..len]);
                    if let Some(body) = response(&raw, false) {
                        return Some(body);
                    }
                }
            }
        }
        if raw.len() > LIMIT {
            return None;
        }
        response(&raw, true)
    }
    fn mode(&self, secret: &str) -> Option<Mode> {
        let v: serde_json::Value = serde_json::from_slice(&self.call(secret, None)?).ok()?;
        Mode::decode(v.get("mode")?.as_str()?)
    }
}
fn handle(transport: &Transport, secret: &str, wanted: Option<Mode>) -> Option<Reading<Proxy>> {
    let before = transport.mode(secret)?;
    if let Some(mode) = wanted.filter(|m| *m != before) {
        let success = transport.call(secret, Some(mode)).is_some();
        let actual = transport.mode(secret);
        return Some(Reading {
            value: actual.map_or(Proxy::Offline, Proxy::Mode),
            error: (!success || actual != Some(mode)).then_some("Clash Verge 未确认切换，请在客户端检查"),
        });
    }
    Some(Reading::new(Proxy::Mode(before)))
}
pub(super) fn inspect(wanted: Option<Mode>) -> Reading<Proxy> {
    let Some(verge) = running() else {
        return Reading::new(Proxy::Absent);
    };
    for cfg in configs(verge) {
        if let Some(pipe) = cfg.pipe {
            if let Some(status) = handle(&Transport::Pipe(pipe), &cfg.secret, wanted) {
                return status;
            }
        }
        if let Some(addr) = cfg.address {
            if let Some(status) = handle(&Transport::Tcp(addr), &cfg.secret, wanted) {
                return status;
            }
        }
    }
    for name in candidates() {
        if let Some(status) = handle(&Transport::Pipe(name), "", wanted) {
            return status;
        }
    }
    Reading::new(Proxy::Offline)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v3_controls_clash_resolves_only_local_controllers() {
        assert_eq!(address("0.0.0.0:9097"), Some("127.0.0.1:9097".parse().unwrap()));
        assert_eq!(address("[::]:9110"), Some("[::1]:9110".parse().unwrap()));
        assert_eq!(address("192.168.1.1:9097"), None);
        assert_eq!(address("example.org:9110"), None);
        assert_eq!(pipe_name(r"\\server\pipe\verge-mihomo-123"), None);
        assert_eq!(
            pipe_name(r"\\.\pipe\verge-mihomo-123").as_deref(),
            Some("verge-mihomo-123")
        );
        let yaml = "secret: 'ours'\nproxies:\n  secret: other\nexternal-controller: :9222 # local\n";
        let cfg = config(std::io::Cursor::new(yaml));
        assert_eq!(cfg.secret, "ours");
        assert_eq!(cfg.address.unwrap().port(), 9222);
        assert!(core_executable(r"C:\Apps\verge-mihomo.exe"));
        assert!(!core_executable(r"C:\Apps\clash-verge-service.exe"));
    }
    #[test]
    fn v3_controls_proxy_accepts_complete_responses_only() {
        assert_eq!(
            response(b"HTTP/1.1 204 No Content\r\n\r\n", false),
            Some(Vec::new())
        );
        let ok = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n123\r\n0\r\n\r\n";
        assert_eq!(response(ok, false), Some(b"123".to_vec()));
        assert!(response(&ok[..ok.len() - 2], true).is_none());
        assert!(response(b"HTTP/1.1 401 Unauthorized\r\n\r\n", true).is_none());
        assert!(response(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc", true).is_none());
        for m in [Mode::Global, Mode::Rule, Mode::Direct] {
            assert_eq!(Mode::decode(m.wire()), Some(m));
            let req = String::from_utf8(request_bytes("", Some(m))).unwrap();
            assert!(req.starts_with("PATCH /configs HTTP/1.1\r\n"));
            assert!(req.ends_with(&format!(r#"{{"mode":"{}"}}"#, m.wire())));
        }
    }
}
