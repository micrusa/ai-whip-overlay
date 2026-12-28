//! Low-overhead detector for active Antigravity and/or Codex prompt execution.

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::ptr;
use std::time::{Duration, Instant, SystemTime};

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;
const SQLITE_OPEN_URI: c_int = 0x0000_0040;

extern "C" {
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn sqlite3_open_v2(
        filename: *const c_char,
        pp_db: *mut *mut c_void,
        flags: c_int,
        z_vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close(db: *mut c_void) -> c_int;
    fn sqlite3_busy_timeout(db: *mut c_void, ms: c_int) -> c_int;
    fn sqlite3_prepare_v2(
        db: *mut c_void,
        z_sql: *const c_char,
        n_byte: c_int,
        pp_stmt: *mut *mut c_void,
        pz_tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_step(stmt: *mut c_void) -> c_int;
    fn sqlite3_column_text(stmt: *mut c_void, i_col: c_int) -> *const c_char;
    fn sqlite3_finalize(stmt: *mut c_void) -> c_int;
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn file_stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

fn scan_proc_flags() -> (Option<c_int>, bool, bool) {
    let mut t3_pid = None;
    let mut standalone_codex = false;
    let mut standalone_agy = false;

    let entries = match fs::read_dir("/proc") {
        Ok(e) => e,
        Err(_) => return (None, false, false),
    };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let pid: c_int = match name_str.parse() {
            Ok(p) if p > 0 => p,
            _ => continue,
        };
        let cmdline_path = entry.path().join("cmdline");
        let raw = match fs::read(cmdline_path) {
            Ok(b) if !b.is_empty() => b,
            _ => continue,
        };

        let parts: Vec<String> = raw
            .split(|&b| b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).to_lowercase())
            .collect();
        if parts.is_empty() {
            continue;
        }

        let joined = parts.join(" ");
        if joined.contains("ai-whip-overlay") {
            continue;
        }

        let exe = Path::new(&parts[0])
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();

        if t3_pid.is_none() && (exe == "t3code" || parts[0].contains("/t3code")) {
            t3_pid = Some(pid);
        }
        if exe == "codex"
            && !joined.contains("codex-usage")
            && !joined.contains("app-server")
            && !joined.contains("mcp-server")
        {
            standalone_codex = true;
        }
        if exe == "agy" && !joined.contains(" usage") && !joined.contains(" acp") {
            standalone_agy = true;
        }
    }

    (t3_pid, standalone_codex, standalone_agy)
}

fn detect_t3_active_providers(db_path: &Path) -> Vec<&'static str> {
    let mut active = Vec::new();
    if !db_path.exists() {
        return active;
    }

    let uri = format!("file:{}?mode=ro", db_path.display());
    let c_uri = match CString::new(uri) {
        Ok(s) => s,
        Err(_) => return active,
    };

    let sql = CString::new(
        "SELECT DISTINCT LOWER(COALESCE(s.provider, pt.provider, '')) \
         FROM orchestration_v2_projection_provider_turns t \
         JOIN orchestration_v2_projection_provider_threads pt \
           ON t.provider_thread_id = pt.provider_thread_id \
         LEFT JOIN orchestration_v2_projection_provider_sessions s \
           ON pt.provider_session_id = s.provider_session_id \
         WHERE t.status = 'running' \
           AND t.completed_at IS NULL \
           AND COALESCE(s.status, 'ready') != 'stopped'",
    )
    .unwrap();

    unsafe {
        let mut db: *mut c_void = ptr::null_mut();
        let rc = sqlite3_open_v2(
            c_uri.as_ptr(),
            &mut db,
            SQLITE_OPEN_READONLY | SQLITE_OPEN_URI,
            ptr::null(),
        );
        if rc != SQLITE_OK || db.is_null() {
            if !db.is_null() {
                sqlite3_close(db);
            }
            return active;
        }

        sqlite3_busy_timeout(db, 300);

        let mut stmt: *mut c_void = ptr::null_mut();
        if sqlite3_prepare_v2(db, sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) == SQLITE_OK
            && !stmt.is_null()
        {
            while sqlite3_step(stmt) == SQLITE_ROW {
                let txt = sqlite3_column_text(stmt, 0);
                if !txt.is_null() {
                    let provider = CStr::from_ptr(txt).to_string_lossy();
                    if (provider.contains("antigravity") || provider.contains("agy"))
                        && !active.contains(&"antigravity")
                    {
                        active.push("antigravity");
                    } else if (provider.contains("codex") || provider.contains("openai"))
                        && !active.contains(&"codex")
                    {
                        active.push("codex");
                    }
                }
            }
            sqlite3_finalize(stmt);
        }

        sqlite3_close(db);
    }

    active
}

fn modified_within(path: &Path, max_age: Duration) -> bool {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(_) => return false,
    };
    let mtime = match meta.modified() {
        Ok(t) => t,
        Err(_) => return false,
    };
    match SystemTime::now().duration_since(mtime) {
        Ok(age) => age <= max_age,
        Err(_) => true,
    }
}

fn detect_standalone_codex_active(sessions_root: &Path) -> bool {
    if !sessions_root.is_dir() {
        return false;
    }
    let newest_subdir = |dir: &Path| -> Option<PathBuf> {
        fs::read_dir(dir)
            .ok()?
            .flatten()
            .filter(|e| e.path().is_dir())
            .max_by_key(|e| e.file_name())
            .map(|e| e.path())
    };
    let year = match newest_subdir(sessions_root) {
        Some(p) => p,
        None => return false,
    };
    let month = match newest_subdir(&year) {
        Some(p) => p,
        None => return false,
    };
    let day = match newest_subdir(&month) {
        Some(p) => p,
        None => return false,
    };

    let newest_file = match fs::read_dir(&day) {
        Ok(rd) => rd
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".jsonl"))
            .filter_map(|e| {
                let mtime = e.metadata().ok()?.modified().ok()?;
                Some((mtime, e.path()))
            })
            .max_by_key(|(mtime, _)| *mtime)
            .map(|(_, p)| p),
        Err(_) => None,
    };

    let path = match newest_file {
        Some(p) => p,
        None => return false,
    };

    if !modified_within(&path, Duration::from_secs(4)) {
        return false;
    }

    if let Ok(mut f) = File::open(&path) {
        if let Ok(len) = f.seek(SeekFrom::End(0)) {
            let start = len.saturating_sub(4096);
            if f.seek(SeekFrom::Start(start)).is_ok() {
                let mut buf = String::new();
                if f.read_to_string(&mut buf).is_ok() {
                    if let Some(last_line) = buf.lines().rev().find(|l| !l.trim().is_empty()) {
                        let lower = last_line.to_lowercase();
                        if lower.contains("turn_complete") || lower.contains("task_complete") {
                            return false;
                        }
                    }
                }
            }
        }
    }

    true
}

fn detect_standalone_antigravity_active(brain_dir: &Path) -> bool {
    let rd = match fs::read_dir(brain_dir) {
        Ok(r) => r,
        Err(_) => return false,
    };
    for entry in rd.flatten() {
        let log_path = entry
            .path()
            .join(".system_generated")
            .join("logs")
            .join("transcript.jsonl");
        if modified_within(&log_path, Duration::from_millis(3500)) {
            return true;
        }
    }
    false
}

pub struct ActivityDetector {
    hold: Duration,
    t3_db: PathBuf,
    t3_wal: PathBuf,
    codex_sessions: PathBuf,
    gemini_brain: PathBuf,
    last_seen: HashMap<&'static str, Instant>,

    // Caching to avoid unnecessary /proc scans & SQLite queries
    last_proc_scan: Option<Instant>,
    t3_pid: Option<c_int>,
    standalone_codex: bool,
    standalone_agy: bool,
    last_db_stamp: Option<(Option<(SystemTime, u64)>, Option<(SystemTime, u64)>)>,
    cached_t3_providers: Vec<&'static str>,
}

impl ActivityDetector {
    pub fn new(hold_seconds: f64) -> Self {
        let home = home_dir();
        Self {
            hold: Duration::from_secs_f64(hold_seconds.max(0.0)),
            t3_db: home.join(".t3/userdata/statev2.sqlite"),
            t3_wal: home.join(".t3/userdata/statev2.sqlite-wal"),
            codex_sessions: home.join(".codex/sessions"),
            gemini_brain: home.join(".gemini/antigravity/brain"),
            last_seen: HashMap::new(),
            last_proc_scan: None,
            t3_pid: None,
            standalone_codex: false,
            standalone_agy: false,
            last_db_stamp: None,
            cached_t3_providers: Vec::new(),
        }
    }

    fn t3_alive(&mut self) -> bool {
        if let Some(pid) = self.t3_pid {
            if unsafe { kill(pid, 0) } == 0 {
                return true;
            }
            self.t3_pid = None;
        }
        false
    }

    pub fn poll(&mut self) -> Vec<&'static str> {
        let now = Instant::now();

        // Only scan /proc every 5s (or immediately if cached t3_pid exited)
        let need_proc_scan = match self.last_proc_scan {
            None => true,
            Some(prev) => now.duration_since(prev) >= Duration::from_secs(5) || !self.t3_alive(),
        };
        if need_proc_scan {
            let (pid, sc, sa) = scan_proc_flags();
            self.t3_pid = pid;
            self.standalone_codex = sc;
            self.standalone_agy = sa;
            self.last_proc_scan = Some(now);
        }

        if self.t3_pid.is_some() {
            // Only query SQLite if statev2.sqlite or its WAL file actually changed!
            let stamp = (file_stamp(&self.t3_db), file_stamp(&self.t3_wal));
            if self.last_db_stamp.as_ref() != Some(&stamp) {
                self.cached_t3_providers = detect_t3_active_providers(&self.t3_db);
                self.last_db_stamp = Some(stamp);
            }
            for &p in &self.cached_t3_providers {
                self.last_seen.insert(p, now);
            }
        } else {
            self.cached_t3_providers.clear();
            self.last_db_stamp = None;
        }

        if self.standalone_codex && detect_standalone_codex_active(&self.codex_sessions) {
            self.last_seen.insert("codex", now);
        }
        if self.standalone_agy || detect_standalone_antigravity_active(&self.gemini_brain) {
            self.last_seen.insert("antigravity", now);
        }

        self.last_seen
            .retain(|_, ts| now.duration_since(*ts) <= self.hold);

        let mut out = Vec::new();
        if self.last_seen.contains_key("antigravity") {
            out.push("antigravity");
        }
        if self.last_seen.contains_key("codex") {
            out.push("codex");
        }
        out
    }
}
