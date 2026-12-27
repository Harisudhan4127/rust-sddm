use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct UserInfo {
    pub username: String,
    pub real_name: String,
    pub avatar: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub name: String,
    pub exec: String,
    pub desktop_type: &'static str,
}

impl SessionInfo {
    pub fn display_label(&self) -> String {
        if self
            .name
            .to_lowercase()
            .contains(&self.desktop_type.to_lowercase())
        {
            self.name.clone()
        } else {
            format!("{} ({})", self.name, self.desktop_type)
        }
    }
}

#[derive(Debug, Clone)]
pub struct SystemInfo {
    pub hostname: String,
    pub os_name: String,
    pub kernel: String,
    pub plasma_version: Option<String>,
    pub users: Vec<UserInfo>,
    pub sessions: Vec<SessionInfo>,
}

impl SystemInfo {
    pub fn collect() -> Self {
        let hostname = read_trimmed("/etc/hostname").unwrap_or_else(|| "Linux".to_string());
        let os_name = read_os_pretty_name().unwrap_or_else(|| "Linux".to_string());
        let kernel = read_trimmed("/proc/sys/kernel/osrelease").unwrap_or_default();
        let plasma_version = detect_plasma_version();
        let users = read_users();
        let sessions = read_sessions();

        Self {
            hostname,
            os_name,
            kernel,
            plasma_version,
            users,
            sessions,
        }
    }

    pub fn subtitle(&self) -> String {
        let mut parts = vec![self.hostname.clone(), self.os_name.clone()];
        if let Some(ref pv) = self.plasma_version {
            parts.push(format!("Plasma {pv}"));
        } else if !self.kernel.is_empty() {
            parts.push(format!("Kernel {}", self.kernel));
        }
        parts.join(" · ")
    }
}

fn read_trimmed(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn read_os_pretty_name() -> Option<String> {
    let content = fs::read_to_string("/etc/os-release").ok()?;
    for line in content.lines() {
        if let Some(val) = line.strip_prefix("PRETTY_NAME=") {
            let trimmed = val.trim().trim_matches('"');
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn detect_plasma_version() -> Option<String> {
    // Lightweight read from dpkg status (no subprocess required)
    let status = fs::read_to_string("/var/lib/dpkg/status").ok()?;
    let mut in_plasma = false;
    for line in status.lines() {
        if line == "Package: plasma-desktop" || line == "Package: plasma-workspace" {
            in_plasma = true;
            continue;
        }
        if line.is_empty() {
            in_plasma = false;
            continue;
        }
        if in_plasma {
            if let Some(ver) = line.strip_prefix("Version: ") {
                let clean = ver
                    .split(':')
                    .last()
                    .unwrap_or(ver)
                    .split('-')
                    .next()
                    .unwrap_or(ver)
                    .trim();
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

fn read_users() -> Vec<UserInfo> {
    let mut users = Vec::new();
    let Ok(content) = fs::read_to_string("/etc/passwd") else {
        return users;
    };
    for line in content.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() < 7 {
            continue;
        }
        let Ok(uid) = fields[2].parse::<u32>() else {
            continue;
        };
        if !(1000..60000).contains(&uid) {
            continue;
        }
        let shell = fields[6];
        if shell.ends_with("nologin") || shell.ends_with("/false") {
            continue;
        }
        let username = fields[0].to_string();
        let gecos = fields[4].split(',').next().unwrap_or("").trim();
        let real_name = if gecos.is_empty() {
            username.clone()
        } else {
            gecos.to_string()
        };
        let home_dir = PathBuf::from(fields[5]);
        let avatar = find_avatar(&home_dir, &username);
        users.push(UserInfo {
            username,
            real_name,
            avatar,
        });
    }
    users
}

fn find_avatar(home: &Path, username: &str) -> Option<PathBuf> {
    let candidates = [
        home.join(".face.icon"),
        home.join(".face"),
        PathBuf::from(format!("/usr/share/sddm/faces/{username}.face.icon")),
    ];
    candidates.into_iter().find(|p| p.exists())
}

fn read_sessions() -> Vec<SessionInfo> {
    let mut sessions = Vec::new();
    let dirs = [
        ("/usr/local/share/wayland-sessions", "Wayland"),
        ("/usr/share/wayland-sessions", "Wayland"),
        ("/usr/local/share/xsessions", "X11"),
        ("/usr/share/xsessions", "X11"),
    ];
    let mut seen: HashMap<String, ()> = HashMap::new();

    for (dir, desktop_type) in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            if let Some(session) = parse_desktop_session(&path, desktop_type) {
                if seen.insert(session.name.clone(), ()).is_none() {
                    sessions.push(session);
                }
            }
        }
    }

    sessions.sort_by(|a, b| a.name.cmp(&b.name));
    if sessions.is_empty() {
        sessions.push(SessionInfo {
            name: "Plasma (Wayland)".to_string(),
            exec: "/usr/bin/startplasma-wayland".to_string(),
            desktop_type: "Wayland",
        });
    }
    sessions
}

fn parse_desktop_session(path: &Path, desktop_type: &'static str) -> Option<SessionInfo> {
    let content = fs::read_to_string(path).ok()?;
    let mut in_entry = false;
    let mut name = None;
    let mut exec = None;
    let mut hidden = false;

    for line in content.lines() {
        let line = line.trim();
        if line == "[Desktop Entry]" {
            in_entry = true;
            continue;
        }
        if line.starts_with('[') {
            in_entry = false;
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some(v) = line.strip_prefix("Name=") {
            name = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("Exec=") {
            exec = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("Hidden=") {
            hidden = v.trim().eq_ignore_ascii_case("true");
        } else if let Some(v) = line.strip_prefix("NoDisplay=") {
            if v.trim().eq_ignore_ascii_case("true") {
                hidden = true;
            }
        }
    }

    if hidden {
        return None;
    }

    Some(SessionInfo {
        name: name?,
        exec: exec?,
        desktop_type,
    })
}
