pub mod dashboard;

use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessesToUpdate, System};

const MAX_INCIDENTS: usize = 100;
const MAX_SCAN_FILES: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WafMode {
    Off = 0,
    Monitor = 1,
    Block = 2,
}

impl WafMode {
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" | "disabled" | "false" => Self::Off,
            "block" | "enforce" | "strict" => Self::Block,
            _ => Self::Monitor,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Off,
            2 => Self::Block,
            _ => Self::Monitor,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Monitor => "monitor",
            Self::Block => "block",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WafIncident {
    pub id: u64,
    pub timestamp: String,
    pub ip: String,
    pub method: String,
    pub path: String,
    pub threat_type: String,
    pub matched_pattern: String,
    pub action: String,
}

#[derive(Debug, Clone)]
pub enum WafDecision {
    Allow,
    Flagged(WafIncident),
    Blocked(WafIncident),
}

pub struct WafEngine {
    mode: AtomicU8,
    blocked_ips: RwLock<HashSet<String>>,
    incidents: RwLock<VecDeque<WafIncident>>,
    total_requests: AtomicU64,
    total_threats: AtomicU64,
    total_blocked: AtomicU64,
    next_id: AtomicU64,
}

static GLOBAL_WAF: OnceLock<Arc<WafEngine>> = OnceLock::new();

impl WafEngine {
    pub fn new(initial_mode: WafMode) -> Self {
        Self {
            mode: AtomicU8::new(initial_mode as u8),
            blocked_ips: RwLock::new(HashSet::new()),
            incidents: RwLock::new(VecDeque::with_capacity(MAX_INCIDENTS)),
            total_requests: AtomicU64::new(0),
            total_threats: AtomicU64::new(0),
            total_blocked: AtomicU64::new(0),
            next_id: AtomicU64::new(1),
        }
    }

    pub fn global() -> &'static Arc<WafEngine> {
        GLOBAL_WAF.get_or_init(|| {
            let mode = WafMode::from_str(&crate::config::monitor().waf_mode);
            Arc::new(Self::new(mode))
        })
    }

    pub fn mode(&self) -> WafMode {
        WafMode::from_u8(self.mode.load(Ordering::Relaxed))
    }

    pub fn set_mode(&self, mode: WafMode) {
        self.mode.store(mode as u8, Ordering::Relaxed);
    }

    pub fn block_ip(&self, ip: &str) {
        let clean = ip.trim().to_string();
        if !clean.is_empty() {
            if let Ok(mut guard) = self.blocked_ips.write() {
                guard.insert(clean);
            }
        }
    }

    pub fn unblock_ip(&self, ip: &str) {
        if let Ok(mut guard) = self.blocked_ips.write() {
            guard.remove(ip.trim());
        }
    }

    pub fn is_ip_blocked(&self, ip: &str) -> bool {
        self.blocked_ips
            .read()
            .map(|g| g.contains(ip))
            .unwrap_or(false)
    }

    pub fn blocked_ips(&self) -> Vec<String> {
        self.blocked_ips
            .read()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn recent_incidents(&self) -> Vec<WafIncident> {
        self.incidents
            .read()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn stats(&self) -> (u64, u64, u64) {
        (
            self.total_requests.load(Ordering::Relaxed),
            self.total_threats.load(Ordering::Relaxed),
            self.total_blocked.load(Ordering::Relaxed),
        )
    }

    fn record_incident(&self, incident: WafIncident) {
        if let Ok(mut guard) = self.incidents.write() {
            if guard.len() >= MAX_INCIDENTS {
                guard.pop_back();
            }
            guard.push_front(incident);
        }
    }

    /// Normalisasi cepat URL-encoded karakter umum & lowercase untuk deteksi signature tanpa regex.
    fn normalize_for_scan(input: &str) -> String {
        let lower = input.to_ascii_lowercase();
        lower
            .replace("%20", " ")
            .replace('+', " ")
            .replace("%27", "'")
            .replace("%22", "\"")
            .replace("%3c", "<")
            .replace("%3e", ">")
            .replace("%2f", "/")
            .replace("%5c", "\\")
            .replace("%2e", ".")
            .replace("%3b", ";")
            .replace("%7c", "|")
    }

    /// Pencarian substring ASCII case-insensitive tanpa alokasi heap.
    #[inline]
    fn contains_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
        if needle.is_empty() {
            return true;
        }
        if haystack.len() < needle.len() {
            return false;
        }
        haystack
            .windows(needle.len())
            .any(|w| w.eq_ignore_ascii_case(needle))
    }

    /// Memindai string input terhadap signature serangan web umum (SQLi, XSS, LFI, CmdInj).
    pub fn scan_signature(input: &str) -> Option<(&'static str, &'static str)> {
        if input.is_empty() {
            return None;
        }

        const SIGNATURES: &[(&str, &str)] = &[
            ("Path Traversal / LFI", "../"),
            ("Path Traversal / LFI", "..\\"),
            ("Path Traversal / LFI", "/etc/passwd"),
            ("Path Traversal / LFI", "/etc/shadow"),
            ("Path Traversal / LFI", "win.ini"),
            ("Sensitive File Probe", "/.env"),
            ("Sensitive File Probe", "/.git/"),
            ("XSS Injection", "<script"),
            ("XSS Injection", "javascript:"),
            ("XSS Injection", "onerror="),
            ("XSS Injection", "onload="),
            ("SQL Injection", "union select"),
            ("SQL Injection", "union all select"),
            ("SQL Injection", "' or 1=1"),
            ("SQL Injection", "\" or 1=1"),
            ("SQL Injection", "' or '1'='1"),
            ("SQL Injection", "; drop table"),
            ("SQL Injection", "xp_cmdshell"),
            ("SQL Injection", "sleep("),
            ("Command Injection", "cmd.exe"),
            ("Command Injection", "powershell "),
            ("Command Injection", "; rm -rf"),
            ("Command Injection", "| bash"),
            ("Command Injection", "| sh "),
        ];

        // Fast-path zero-allocation untuk URL/header normal tanpa encoding `%` atau `+`.
        if !input.as_bytes().iter().any(|&b| b == b'%' || b == b'+') {
            let bytes = input.as_bytes();
            for &(threat, pat) in SIGNATURES {
                if Self::contains_ascii_ci(bytes, pat.as_bytes()) {
                    return Some((threat, pat));
                }
            }
            return None;
        }

        let norm = Self::normalize_for_scan(input);

        for &(threat, pat) in SIGNATURES {
            if norm.contains(pat) {
                return Some((threat, pat));
            }
        }
        None
    }

    pub fn inspect_request(
        &self,
        ip: &str,
        method: &str,
        path_and_query: &str,
        user_agent: &str,
    ) -> WafDecision {
        self.total_requests.fetch_add(1, Ordering::Relaxed);

        let mode = self.mode();
        if mode == WafMode::Off {
            return WafDecision::Allow;
        }

        if self.is_ip_blocked(ip) {
            self.total_blocked.fetch_add(1, Ordering::Relaxed);
            let incident = WafIncident {
                id: self.next_id.fetch_add(1, Ordering::Relaxed),
                timestamp: crate::support::time::now_sql(),
                ip: ip.to_string(),
                method: method.to_string(),
                path: path_and_query.chars().take(160).collect(),
                threat_type: "Blocked IP".to_string(),
                matched_pattern: "ip_blacklist".to_string(),
                action: "Blocked".to_string(),
            };
            self.record_incident(incident.clone());
            return WafDecision::Blocked(incident);
        }

        let hit = Self::scan_signature(path_and_query)
            .or_else(|| Self::scan_signature(user_agent));

        if let Some((threat_type, pattern)) = hit {
            self.total_threats.fetch_add(1, Ordering::Relaxed);
            let is_block = mode == WafMode::Block;
            if is_block {
                self.total_blocked.fetch_add(1, Ordering::Relaxed);
            }
            let incident = WafIncident {
                id: self.next_id.fetch_add(1, Ordering::Relaxed),
                timestamp: crate::support::time::now_sql(),
                ip: ip.to_string(),
                method: method.to_string(),
                path: path_and_query.chars().take(160).collect(),
                threat_type: threat_type.to_string(),
                matched_pattern: pattern.to_string(),
                action: if is_block { "Blocked" } else { "Flagged" }.to_string(),
            };
            self.record_incident(incident.clone());
            return if is_block {
                WafDecision::Blocked(incident)
            } else {
                WafDecision::Flagged(incident)
            };
        }

        WafDecision::Allow
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TelemetrySnapshot {
    pub cpu_percent: f32,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub ram_percent: f32,
    pub app_rss_mb: f64,
    pub uptime_seconds: u64,
    pub os_name: String,
    pub cpu_cores: usize,
}

type TelemetryCacheEntry = (Instant, Mutex<Option<(Instant, TelemetrySnapshot)>>);
static TELEMETRY_CACHE: OnceLock<TelemetryCacheEntry> = OnceLock::new();

pub fn collect_system_telemetry() -> TelemetrySnapshot {
    let (boot_time, cache_lock) = TELEMETRY_CACHE.get_or_init(|| (Instant::now(), Mutex::new(None)));
    if let Ok(guard) = cache_lock.lock() {
        if let Some((ts, snap)) = guard.as_ref() {
            if ts.elapsed() < Duration::from_secs(2) {
                return snap.clone();
            }
        }
    }

    let mut sys = System::new();
    sys.refresh_cpu_usage();
    sys.refresh_memory();

    let pid = Pid::from_u32(std::process::id());
    sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    let app_rss_bytes = sys.process(pid).map(|p| p.memory()).unwrap_or(0);

    let ram_total_mb = sys.total_memory() / (1024 * 1024);
    let ram_used_mb = sys.used_memory() / (1024 * 1024);
    let ram_percent = if ram_total_mb > 0 {
        ((ram_used_mb as f32 / ram_total_mb as f32) * 100.0 * 10.0).round() / 10.0
    } else {
        0.0
    };

    let cpu_percent = (sys.global_cpu_usage() * 10.0).round() / 10.0;
    let snap = TelemetrySnapshot {
        cpu_percent,
        ram_used_mb,
        ram_total_mb,
        ram_percent,
        app_rss_mb: ((app_rss_bytes as f64 / (1024.0 * 1024.0)) * 100.0).round() / 100.0,
        uptime_seconds: boot_time.elapsed().as_secs(),
        os_name: System::long_os_version().unwrap_or_else(|| std::env::consts::OS.to_string()),
        cpu_cores: sys.cpus().len(),
    };

    if let Ok(mut guard) = cache_lock.lock() {
        *guard = Some((Instant::now(), snap.clone()));
    }

    snap
}

#[derive(Debug, Clone, Serialize)]
pub struct IntegrityFinding {
    pub severity: String,
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct IntegrityReport {
    pub scanned_files: usize,
    pub status: String,
    pub findings: Vec<IntegrityFinding>,
}

/// Memindai direktori upload publik & `public/` untuk mendeteksi file berbahaya / menyamar (magic-bytes).
pub fn scan_integrity() -> IntegrityReport {
    let mut findings = Vec::new();
    let mut scanned_files = 0usize;

    let app_cfg = crate::config::app();
    if !app_cfg.has_secure_key() {
        findings.push(IntegrityFinding {
            severity: "warning".to_string(),
            path: ".env (APP_KEY)".to_string(),
            reason: "APP_KEY masih kosong atau menggunakan nilai placeholder default.".to_string(),
        });
    }
    if app_cfg.is_production() && app_cfg.debug {
        findings.push(IntegrityFinding {
            severity: "critical".to_string(),
            path: ".env (APP_DEBUG)".to_string(),
            reason: "APP_DEBUG=true aktif di lingkungan production.".to_string(),
        });
    }

    for root in ["storage/app/public", "public"] {
        let root_path = Path::new(root);
        if !root_path.exists() {
            continue;
        }
        scan_dir_recursive(root_path, &mut scanned_files, &mut findings, 0);
        if scanned_files >= MAX_SCAN_FILES {
            break;
        }
    }

    let status = if findings.iter().any(|f| f.severity == "critical") {
        "critical"
    } else if !findings.is_empty() {
        "warning"
    } else {
        "clean"
    }
    .to_string();

    IntegrityReport {
        scanned_files,
        status,
        findings,
    }
}

fn scan_dir_recursive(
    dir: &Path,
    scanned: &mut usize,
    findings: &mut Vec<IntegrityFinding>,
    depth: usize,
) {
    if depth > 4 || *scanned >= MAX_SCAN_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if *scanned >= MAX_SCAN_FILES {
            break;
        }
        let path = entry.path();
        if path.is_dir() {
            scan_dir_recursive(&path, scanned, findings, depth + 1);
            continue;
        }
        *scanned += 1;
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        const DANGEROUS_EXT: &[&str] = &["php", "phtml", "exe", "dll", "bat", "cmd", "ps1", "sh", "vbs"];
        if DANGEROUS_EXT.contains(&ext.as_str()) {
            findings.push(IntegrityFinding {
                severity: "critical".to_string(),
                path: path.display().to_string(),
                reason: format!("Ekstensi skrip/executable berbahaya (.{}) ditemukan di folder publik/storage.", ext),
            });
            continue;
        }

        // Cek magic bytes untuk file gambar / dokumen yang menyamar
        if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "gif" | "webp" | "pdf" | "svg") {
            if let Ok(mut f) = fs::File::open(&path) {
                let mut head = [0u8; 32];
                if let Ok(n) = f.read(&mut head) {
                    let slice = &head[..n];
                    let lower = String::from_utf8_lossy(slice).to_ascii_lowercase();
                    if slice.starts_with(b"MZ") || slice.starts_with(b"\x7fELF") {
                        findings.push(IntegrityFinding {
                            severity: "critical".to_string(),
                            path: path.display().to_string(),
                            reason: "File menyamar sebagai media tetapi berisi header binary executable (MZ/ELF).".to_string(),
                        });
                    } else if lower.contains("<?php") || (ext != "svg" && lower.contains("<script")) {
                        findings.push(IntegrityFinding {
                            severity: "critical".to_string(),
                            path: path.display().to_string(),
                            reason: "File media mengandung payload skrip mencurigakan (<?php / <script).".to_string(),
                        });
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_waf_detects_and_blocks_patterns() {
        let waf = WafEngine::new(WafMode::Monitor);
        match waf.inspect_request("10.0.0.5", "GET", "/search?q=1%27%20OR%201=1", "curl/8.0") {
            WafDecision::Flagged(inc) => {
                assert_eq!(inc.threat_type, "SQL Injection");
                assert_eq!(inc.action, "Flagged");
            }
            other => panic!("Expected Flagged, got {:?}", other),
        }

        // Toggle to Block mode from dashboard
        waf.set_mode(WafMode::Block);
        match waf.inspect_request("10.0.0.5", "GET", "/download?f=../../etc/passwd", "Mozilla") {
            WafDecision::Blocked(inc) => {
                assert_eq!(inc.threat_type, "Path Traversal / LFI");
                assert_eq!(inc.action, "Blocked");
            }
            other => panic!("Expected Blocked, got {:?}", other),
        }

        // Explicit IP blacklist works even in Monitor mode
        waf.set_mode(WafMode::Monitor);
        waf.block_ip("192.168.1.99");
        match waf.inspect_request("192.168.1.99", "GET", "/api/users", "Mozilla") {
            WafDecision::Blocked(inc) => assert_eq!(inc.threat_type, "Blocked IP"),
            other => panic!("Expected IP Blocked, got {:?}", other),
        }
        waf.unblock_ip("192.168.1.99");
        assert!(matches!(
            waf.inspect_request("192.168.1.99", "GET", "/api/users", "Mozilla"),
            WafDecision::Allow
        ));
    }
}
