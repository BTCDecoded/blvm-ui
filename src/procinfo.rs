//! Process lookups used to find, stop, and restart the node.
//!
//! The implementation is picked by the build target (`cargo build --target …`):
//! Linux (including Docker images for Umbrel / Start9) reads `/proc` directly, so it
//! needs no `lsof` or `ps` in the image. Other Unix targets (macOS, BSD) use `lsof`
//! and `ps`. Linux still falls back to `lsof` / `ps` if `/proc` gives no answer.

use std::path::PathBuf;
use std::process::Command;

/// PIDs listening on this TCP port.
pub fn listener_pids(port: u16) -> Vec<u32> {
    #[cfg(target_os = "linux")]
    {
        let pids = linux::listener_pids(port);
        if !pids.is_empty() {
            return pids;
        }
    }
    #[cfg(windows)]
    {
        return windows::listener_pids(port);
    }
    #[cfg(not(windows))]
    lsof_listener_pids(port)
}

/// Short process name.
pub fn comm(pid: u32) -> Option<String> {
    #[cfg(target_os = "linux")]
    if let Some(c) = linux::comm(pid) {
        return Some(c);
    }
    #[cfg(windows)]
    {
        return windows::comm(pid);
    }
    #[cfg(not(windows))]
    {
        let out = Command::new("ps").args(["-p", &pid.to_string(), "-o", "comm="]).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
}

/// Full argv of a running process.
pub fn argv(pid: u32) -> Option<Vec<String>> {
    #[cfg(target_os = "linux")]
    if let Some(a) = linux::argv(pid) {
        return Some(a);
    }
    #[cfg(windows)]
    {
        return windows::argv(pid);
    }
    #[cfg(not(windows))]
    {
        let out = Command::new("ps").args(["-p", &pid.to_string(), "-www", "-o", "args="]).output().ok()?;
        if !out.status.success() {
            return None;
        }
        // Our start commands do not use quoted arguments.
        let argv: Vec<String> = String::from_utf8_lossy(&out.stdout).split_whitespace().map(str::to_string).collect();
        (!argv.is_empty()).then_some(argv)
    }
}

/// Working directory of a running process.
pub fn cwd(pid: u32) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    if let Some(p) = linux::cwd(pid) {
        return Some(p);
    }
    #[cfg(windows)]
    {
        let _ = pid;
        return None;
    }
    #[cfg(not(windows))]
    {
        let out = Command::new("lsof").args(["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"]).output().ok()?;
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| l.strip_prefix('n'))
            .map(PathBuf::from)
            .find(|p| p.is_dir())
    }
}

/// Process start identifier: clock ticks since boot from `/proc` on Linux, or hashed `lstart` from `ps` on
/// macOS/BSD. `None` when the process is gone or cannot be inspected. A reused pid has a different value.
pub fn start_ticks(pid: u32) -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        return linux::start_ticks(pid);
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        let out = Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "lstart="])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if s.is_empty() {
            return None;
        }
        // FNV-1a 64-bit hash of the exact process start timestamp string.
        let mut h: u64 = 0xcbf29ce484222325;
        for b in s.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        return Some(h);
    }
    #[cfg(windows)]
    {
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("(Get-Process -Id {pid} -ErrorAction SilentlyContinue).StartTime.ToFileTimeUtc()"),
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        return String::from_utf8_lossy(&out.stdout).trim().parse::<u64>().ok();
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        None
    }
}

/// Parent process id.
pub fn ppid(pid: u32) -> Option<u32> {
    #[cfg(target_os = "linux")]
    if let Some(p) = linux::ppid(pid) {
        return Some(p);
    }
    #[cfg(windows)]
    {
        return windows::ppid(pid);
    }
    #[cfg(not(windows))]
    {
        let out = Command::new("ps").args(["-p", &pid.to_string(), "-o", "ppid="]).output().ok()?;
        if !out.status.success() {
            return None;
        }
        String::from_utf8_lossy(&out.stdout).trim().parse().ok()
    }
}

/// `pid` is `root` or one of its descendants (walks parents, at most 16 levels).
pub fn is_same_or_descendant(pid: u32, root: u32) -> bool {
    let mut cur = pid;
    for _ in 0..16 {
        if cur == root {
            return true;
        }
        match ppid(cur) {
            Some(p) if p > 1 && p != cur => cur = p,
            _ => return false,
        }
    }
    false
}

/// `Some((pid, name))` for the first process listening on `port` that is not `ours` (nor a child of it).
/// `ours: None` means any listener counts. `name` is the executable's file name, or `?`.
pub fn foreign_listener(port: u16, ours: Option<u32>) -> Option<(u32, String)> {
    let pid = listener_pids(port)
        .into_iter()
        .find(|p| ours.is_none_or(|o| !is_same_or_descendant(*p, o)))?;
    let name = comm(pid)
        .and_then(|c| std::path::Path::new(c.trim()).file_name().map(|n| n.to_string_lossy().into_owned()))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "?".into());
    Some((pid, name))
}

#[cfg(not(windows))]
fn lsof_listener_pids(port: u16) -> Vec<u32> {
    let Ok(out) = Command::new("lsof").args(["-nP", &format!("-iTCP:{port}"), "-sTCP:LISTEN", "-t"]).output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout).split_whitespace().filter_map(|w| w.parse().ok()).collect()
}

/// Parse Windows `netstat -ano -p tcp` output for PIDs listening on `port`.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn parse_windows_netstat_listeners(text: &str, port: u16) -> Vec<u32> {
    let suffix = format!(":{port}");
    let mut pids = Vec::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 {
            continue;
        }
        if !cols[0].eq_ignore_ascii_case("TCP") {
            continue;
        }
        if !cols[1].ends_with(&suffix) {
            continue;
        }
        if !cols[3].eq_ignore_ascii_case("LISTENING") {
            continue;
        }
        if let Ok(pid) = cols[4].parse::<u32>() {
            if pid > 0 && !pids.contains(&pid) {
                pids.push(pid);
            }
        }
    }
    pids
}

/// Parse Windows `tasklist /FI "PID eq <pid>" /FO CSV /NH` output into the image name.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn parse_windows_tasklist_comm(text: &str, pid: u32) -> Option<String> {
    let pid_str = pid.to_string();
    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('"') {
            continue;
        }
        let mut parts = trimmed.split("\",\"").map(|s| s.trim_matches('"'));
        let name = parts.next()?;
        let found_pid = parts.next()?;
        if found_pid == pid_str && !name.is_empty() {
            return Some(name.to_string());
        }
    }
    None
}

#[cfg(windows)]
mod windows {
    use super::{parse_windows_netstat_listeners, parse_windows_tasklist_comm};
    use std::process::Command;

    pub fn listener_pids(port: u16) -> Vec<u32> {
        let Ok(out) = Command::new("netstat").args(["-ano", "-p", "tcp"]).output() else {
            return Vec::new();
        };
        if !out.status.success() {
            return Vec::new();
        }
        parse_windows_netstat_listeners(&String::from_utf8_lossy(&out.stdout), port)
    }

    pub fn comm(pid: u32) -> Option<String> {
        let out = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        parse_windows_tasklist_comm(&String::from_utf8_lossy(&out.stdout), pid)
    }

    pub fn argv(pid: u32) -> Option<Vec<String>> {
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("(Get-CimInstance Win32_Process -Filter 'ProcessId={pid}').CommandLine"),
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let line = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if line.is_empty() {
            return None;
        }
        let argv: Vec<String> = line
            .split_whitespace()
            .map(|s| s.trim_matches('"').to_string())
            .filter(|s| !s.is_empty())
            .collect();
        (!argv.is_empty()).then_some(argv)
    }

    pub fn ppid(pid: u32) -> Option<u32> {
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("(Get-CimInstance Win32_Process -Filter 'ProcessId={pid}').ParentProcessId"),
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        String::from_utf8_lossy(&out.stdout).trim().parse().ok()
    }
}

/// Socket inodes in LISTEN state on `port`, from `/proc/net/tcp` or `tcp6` text.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn listen_inodes(proc_net_tcp: &str, port: u16) -> Vec<u64> {
    const LISTEN: &str = "0A";
    proc_net_tcp
        .lines()
        .skip(1)
        .filter_map(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            let local_port = cols.get(1)?.rsplit_once(':')?.1;
            let p = u16::from_str_radix(local_port, 16).ok()?;
            (p == port && *cols.get(3)? == LISTEN).then(|| cols.get(9)?.parse().ok())?
        })
        .filter(|inode| *inode != 0)
        .collect()
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::PathBuf;

    pub fn listener_pids(port: u16) -> Vec<u32> {
        let mut inodes = Vec::new();
        for f in ["/proc/net/tcp", "/proc/net/tcp6"] {
            if let Ok(text) = std::fs::read_to_string(f) {
                inodes.extend(super::listen_inodes(&text, port));
            }
        }
        if inodes.is_empty() {
            return Vec::new();
        }
        let wanted: Vec<String> = inodes.iter().map(|i| format!("socket:[{i}]")).collect();
        let Ok(procs) = std::fs::read_dir("/proc") else {
            return Vec::new();
        };
        let mut pids = Vec::new();
        for entry in procs.flatten() {
            let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else {
                continue;
            };
            let Ok(fds) = std::fs::read_dir(entry.path().join("fd")) else {
                continue; // Not ours, or exited.
            };
            let owns = fds.flatten().any(|fd| {
                std::fs::read_link(fd.path())
                    .map(|t| wanted.iter().any(|w| t.as_os_str() == w.as_str()))
                    .unwrap_or(false)
            });
            if owns {
                pids.push(pid);
            }
        }
        pids
    }

    pub fn ppid(pid: u32) -> Option<u32> {
        // `pid (comm) S ppid ...`: comm may contain spaces and parentheses, so split after the last ')'.
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let rest = &stat[stat.rfind(')')? + 1..];
        rest.split_whitespace().nth(1)?.parse().ok()
    }

    pub fn comm(pid: u32) -> Option<String> {
        std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| s.trim().to_string())
    }

    pub fn argv(pid: u32) -> Option<Vec<String>> {
        let raw = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        let argv: Vec<String> = raw
            .split(|b| *b == 0)
            .filter(|a| !a.is_empty())
            .map(|a| String::from_utf8_lossy(a).into_owned())
            .collect();
        (!argv.is_empty()).then_some(argv)
    }

    pub fn cwd(pid: u32) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{pid}/cwd")).ok().filter(|p| p.is_dir())
    }

    /// `starttime` from `/proc/<pid>/stat` (clock ticks since boot). A reused pid has a different value.
    pub fn start_ticks(pid: u32) -> Option<u64> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let rest = &stat[stat.rfind(')')? + 1..];
        // Field 22 of the whole line. After `pid (comm)`, that is whitespace field 20 (0-based 19).
        rest.split_whitespace().nth(19)?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_listening_socket_inode_for_port() {
        // 0x47D4 = 18388 listening; 0x4844 = 18500 established; 0x47D4 again but not LISTEN.
        let text = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
   0: 0100007F:47D4 00000000:0000 0A 00000000:00000000 00:00000000 00000000   501        0 123456 1 0000000000000000 100 0 0 10 0\n\
   1: 0100007F:4844 0100007F:C350 01 00000000:00000000 00:00000000 00000000   501        0 654321 1 0000000000000000 20 4 30 10 -1\n\
   2: 0100007F:47D4 0100007F:C351 01 00000000:00000000 00:00000000 00000000   501        0 777777 1 0000000000000000 20 4 30 10 -1\n";
        assert_eq!(listen_inodes(text, 18388), vec![123456]);
        assert!(listen_inodes(text, 18500).is_empty());
        assert!(listen_inodes("", 18388).is_empty());
    }

    #[test]
    fn windows_netstat_and_tasklist_parsers() {
        let netstat = "\
Active Connections\n\
  Proto  Local Address          Foreign Address        State           PID\n\
  TCP    127.0.0.1:48332        0.0.0.0:0              LISTENING       4242\n\
  TCP    127.0.0.1:48332        127.0.0.1:51111        ESTABLISHED     4242\n\
  TCP    [::1]:8332             [::]:0                 LISTENING       9001\n";
        assert_eq!(parse_windows_netstat_listeners(netstat, 48332), vec![4242]);
        assert_eq!(parse_windows_netstat_listeners(netstat, 8332), vec![9001]);
        assert!(parse_windows_netstat_listeners(netstat, 18443).is_empty());

        let tasklist = "\"blvm.exe\",\"4242\",\"Console\",\"1\",\"48,120 K\"\r\n";
        assert_eq!(parse_windows_tasklist_comm(tasklist, 4242).as_deref(), Some("blvm.exe"));
        assert_eq!(parse_windows_tasklist_comm("INFO: No tasks are running which match the specified criteria.\r\n", 4242), None);
    }

    #[test]
    fn looks_up_this_process() {
        let me = std::process::id();
        assert!(comm(me).is_some_and(|c| !c.is_empty()));
        assert!(argv(me).is_some_and(|a| !a.is_empty()));
        // Windows `cwd` is unimplemented: the lookup always returns None.
        #[cfg(unix)]
        assert!(cwd(me).is_some());
    }

    #[test]
    fn parents_and_descendants() {
        let me = std::process::id();
        assert!(ppid(me).is_some_and(|p| p > 0));
        #[cfg(unix)]
        let mut child = Command::new("sleep").arg("5").spawn().unwrap();
        #[cfg(windows)]
        let mut child = Command::new("ping").args(["-n", "6", "127.0.0.1"]).spawn().unwrap();
        assert_eq!(ppid(child.id()), Some(me));
        assert!(is_same_or_descendant(child.id(), me));
        assert!(is_same_or_descendant(me, me));
        assert!(!is_same_or_descendant(me, child.id()));
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn foreign_listener_names_the_owner_and_skips_the_node_and_its_children() {
        // This test process listens, so it is the "foreign" owner for a node that is not it ...
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let me = std::process::id();
        let (pid, name) = foreign_listener(port, None).expect("a listener");
        assert_eq!(pid, me);
        assert!(!name.is_empty());
        assert_eq!(foreign_listener(port, Some(1)).map(|f| f.0), Some(me), "not the node's");
        // ... but it is not foreign to a node that is (or contains) the listener.
        assert_eq!(foreign_listener(port, Some(me)), None);
        drop(l);
        assert_eq!(foreign_listener(port, None), None, "nobody listens any more");
    }
}
