use std::collections::{HashMap, HashSet};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InternetState {
    Full,
    Limited,
    Portal,
    None,
    Unknown,
}

impl InternetState {
    pub fn label(&self, any_connected: bool) -> &'static str {
        match self {
            InternetState::Full => "Internet connected",
            InternetState::Limited => "Limited connectivity",
            InternetState::Portal => "Sign-in required (portal)",
            InternetState::None => "No internet access",
            InternetState::Unknown => {
                if any_connected {
                    "Connected"
                } else {
                    "Offline"
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal: u8,
    pub security: String,
    pub active: bool,
    pub saved: bool,
}

impl WifiNetwork {
    pub fn is_secured(&self) -> bool {
        let s = self.security.trim();
        !s.is_empty() && s != "--"
    }
}

#[derive(Debug, Clone)]
pub struct NetworkSnapshot {
    pub has_wifi_adapter: bool,
    pub wifi_enabled: bool,
    pub wifi_hw_enabled: bool,
    pub wired_connected: bool,
    pub wired_name: String,
    pub active_wifi_ssid: Option<String>,
    pub active_wifi_signal: Option<u8>,
    pub internet: InternetState,
    pub networks: Vec<WifiNetwork>,
    pub error: Option<String>,
}

impl Default for NetworkSnapshot {
    fn default() -> Self {
        Self {
            has_wifi_adapter: false,
            wifi_enabled: false,
            wifi_hw_enabled: true,
            wired_connected: false,
            wired_name: String::new(),
            active_wifi_ssid: None,
            active_wifi_signal: None,
            internet: InternetState::Unknown,
            networks: Vec::new(),
            error: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BtDevice {
    pub address: String,
    pub name: String,
    pub paired: bool,
    pub connected: bool,
    pub battery: Option<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct BluetoothSnapshot {
    pub has_adapter: bool,
    pub adapter_name: String,
    pub adapter_address: String,
    pub powered: bool,
    pub blocked: bool,
    pub discovering: bool,
    pub devices: Vec<BtDevice>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ConnectivitySnapshot {
    pub network: NetworkSnapshot,
    pub bluetooth: BluetoothSnapshot,
}

impl ConnectivitySnapshot {
    pub fn collect() -> Self {
        Self {
            network: collect_network(),
            bluetooth: collect_bluetooth(),
        }
    }
}

/// Split an `nmcli -t` line on unescaped `:`, unescaping `\:`, `\\`.
pub fn split_nmcli_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                current.push(next);
            }
        } else if c == ':' {
            fields.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    fields.push(current);
    fields
}

fn run_cmd(prog: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(prog)
        .args(args)
        .output()
        .map_err(|e| format!("{prog} unavailable: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if output.status.success() {
        Ok(stdout)
    } else if !stderr.is_empty() {
        Err(stderr)
    } else if !stdout.is_empty() {
        Err(stdout)
    } else {
        Err(format!("{prog} exited with {}", output.status))
    }
}

pub fn collect_network() -> NetworkSnapshot {
    let mut snap = NetworkSnapshot::default();

    // Check rfkill for Wi-Fi hard block
    if let Ok(rf_out) = run_cmd("rfkill", &["-J", "list", "wifi"]) {
        if rf_out.contains("\"hard\":\"blocked\"") {
            snap.wifi_hw_enabled = false;
        }
    }

    // Radio state
    match run_cmd("nmcli", &["radio", "wifi"]) {
        Ok(out) => {
            snap.wifi_enabled = out.trim().eq_ignore_ascii_case("enabled");
        }
        Err(e) => {
            snap.error = Some(e);
            return snap;
        }
    }

    // Connectivity state
    if let Ok(out) = run_cmd("nmcli", &["networking", "connectivity"]) {
        snap.internet = match out.trim().to_lowercase().as_str() {
            "full" => InternetState::Full,
            "limited" => InternetState::Limited,
            "portal" => InternetState::Portal,
            "none" => InternetState::None,
            _ => InternetState::Unknown,
        };
    }

    // Device status
    if let Ok(out) = run_cmd("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "dev", "status"]) {
        for line in out.lines() {
            let fields = split_nmcli_line(line);
            if fields.len() < 4 {
                continue;
            }
            let dev_type = fields[1].as_str();
            let state = fields[2].as_str();
            let conn = fields[3].as_str();
            if dev_type == "wifi" {
                snap.has_wifi_adapter = true;
                if state == "connected" && !conn.is_empty() && conn != "--" {
                    snap.active_wifi_ssid = Some(conn.to_string());
                }
            } else if dev_type == "ethernet" && state == "connected" {
                snap.wired_connected = true;
                snap.wired_name = if conn.is_empty() || conn == "--" {
                    fields[0].clone()
                } else {
                    conn.to_string()
                };
            }
        }
    }

    // Saved Wi-Fi connection names
    let mut saved: HashSet<String> = HashSet::new();
    if let Ok(out) = run_cmd("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show"]) {
        for line in out.lines() {
            let fields = split_nmcli_line(line);
            if fields.len() >= 2 && (fields[1] == "802-11-wireless" || fields[1] == "wifi") {
                saved.insert(fields[0].clone());
            }
        }
    }

    // Available Wi-Fi networks
    if snap.has_wifi_adapter && snap.wifi_enabled {
        if let Ok(out) = run_cmd(
            "nmcli",
            &[
                "-t",
                "-f",
                "ACTIVE,SSID,SIGNAL,SECURITY",
                "dev",
                "wifi",
                "list",
                "--rescan",
                "no",
            ],
        ) {
            let mut map: HashMap<String, WifiNetwork> = HashMap::new();
            for line in out.lines() {
                let fields = split_nmcli_line(line);
                if fields.len() < 4 {
                    continue;
                }
                let active = fields[0] == "yes";
                let ssid = fields[1].trim().to_string();
                if ssid.is_empty() {
                    continue;
                }
                let signal = fields[2].trim().parse::<u8>().unwrap_or(0);
                let security = fields[3].trim().to_string();
                let is_saved = saved.contains(&ssid);

                if active {
                    snap.active_wifi_ssid = Some(ssid.clone());
                    snap.active_wifi_signal = Some(signal);
                }

                let candidate = WifiNetwork {
                    ssid: ssid.clone(),
                    signal,
                    security,
                    active,
                    saved: is_saved,
                };

                match map.get(&ssid) {
                    None => {
                        map.insert(ssid, candidate);
                    }
                    Some(existing) => {
                        let replace = (candidate.active && !existing.active)
                            || (!existing.active && candidate.signal > existing.signal);
                        if replace {
                            map.insert(ssid, candidate);
                        }
                    }
                }
            }
            let mut list: Vec<WifiNetwork> = map.into_values().collect();
            list.sort_by(|a, b| {
                b.active
                    .cmp(&a.active)
                    .then(b.saved.cmp(&a.saved))
                    .then(b.signal.cmp(&a.signal))
            });
            snap.networks = list;
        }
    }

    snap
}

pub fn set_wifi_enabled(enabled: bool) -> Result<(), String> {
    let val = if enabled { "on" } else { "off" };
    run_cmd("nmcli", &["radio", "wifi", val]).map(|_| ())
}

pub fn rescan_wifi() -> Result<(), String> {
    run_cmd("nmcli", &["dev", "wifi", "rescan"]).map(|_| ())
}

pub fn connect_wifi(ssid: &str, password: Option<&str>, is_saved: bool) -> Result<(), String> {
    if is_saved && password.is_none() {
        run_cmd("nmcli", &["connection", "up", ssid]).map(|_| ())
    } else if let Some(pw) = password {
        run_cmd("nmcli", &["dev", "wifi", "connect", ssid, "password", pw]).map(|_| ())
    } else {
        run_cmd("nmcli", &["dev", "wifi", "connect", ssid]).map(|_| ())
    }
}

pub fn disconnect_wifi(ssid: &str) -> Result<(), String> {
    run_cmd("nmcli", &["connection", "down", ssid]).map(|_| ())
}

pub fn collect_bluetooth() -> BluetoothSnapshot {
    let mut snap = BluetoothSnapshot::default();

    // Check rfkill block status
    if let Ok(out) = run_cmd("rfkill", &["-J", "list", "bluetooth"]) {
        if out.contains("\"soft\":\"blocked\"") || out.contains("\"hard\":\"blocked\"") {
            snap.blocked = true;
        }
    }

    // Controller info
    match run_cmd("bluetoothctl", &["show"]) {
        Ok(out) => {
            if out.contains("No default controller available") {
                return snap;
            }
            for line in out.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("Controller ") {
                    snap.has_adapter = true;
                    snap.adapter_address = rest
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .to_string();
                } else if let Some(rest) = t.strip_prefix("Alias: ") {
                    snap.adapter_name = rest.trim().to_string();
                } else if let Some(rest) = t.strip_prefix("Name: ") {
                    if snap.adapter_name.is_empty() {
                        snap.adapter_name = rest.trim().to_string();
                    }
                } else if let Some(rest) = t.strip_prefix("Powered: ") {
                    snap.powered = rest.trim().eq_ignore_ascii_case("yes");
                } else if let Some(rest) = t.strip_prefix("Discovering: ") {
                    snap.discovering = rest.trim().eq_ignore_ascii_case("yes");
                }
            }
        }
        Err(e) => {
            snap.error = Some(e);
            return snap;
        }
    }

    if !snap.has_adapter || !snap.powered || snap.blocked {
        return snap;
    }

    // Paired & known devices
    let paired_addrs: HashSet<String> = run_cmd("bluetoothctl", &["devices", "Paired"])
        .map(|o| parse_bt_addrs(&o))
        .unwrap_or_default();
    let connected_addrs: HashSet<String> = run_cmd("bluetoothctl", &["devices", "Connected"])
        .map(|o| parse_bt_addrs(&o))
        .unwrap_or_default();

    if let Ok(out) = run_cmd("bluetoothctl", &["devices"]) {
        for line in out.lines() {
            let t = line.trim();
            let Some(rest) = t.strip_prefix("Device ") else {
                continue;
            };
            let mut parts = rest.splitn(2, ' ');
            let addr = parts.next().unwrap_or("").trim().to_string();
            let name = parts.next().unwrap_or("").trim().to_string();
            if addr.is_empty() {
                continue;
            }
            let display_name = if name.is_empty() { addr.clone() } else { name };
            let connected = connected_addrs.contains(&addr);
            let paired = paired_addrs.contains(&addr);
            let battery = if connected {
                read_bt_battery(&addr)
            } else {
                None
            };
            snap.devices.push(BtDevice {
                address: addr,
                name: display_name,
                paired,
                connected,
                battery,
            });
        }
    }

    snap.devices.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then(b.paired.cmp(&a.paired))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    snap
}

fn parse_bt_addrs(out: &str) -> HashSet<String> {
    out.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("Device ")?;
            rest.split_whitespace().next().map(|s| s.to_string())
        })
        .collect()
}

fn read_bt_battery(address: &str) -> Option<u8> {
    let out = run_cmd("bluetoothctl", &["info", address]).ok()?;
    for line in out.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Battery Percentage:") {
            // Format: "Battery Percentage: 0x5a (90)"
            if let Some(start) = rest.find('(') {
                if let Some(end) = rest[start + 1..].find(')') {
                    let num = &rest[start + 1..start + 1 + end];
                    return num.trim().parse::<u8>().ok();
                }
            }
        }
    }
    None
}

pub fn set_bluetooth_powered(enabled: bool) -> Result<(), String> {
    if enabled {
        let _ = run_cmd("rfkill", &["unblock", "bluetooth"]);
    }
    let val = if enabled { "on" } else { "off" };
    run_cmd("bluetoothctl", &["power", val]).map(|_| ())
}

pub fn scan_bluetooth_brief() -> Result<(), String> {
    run_cmd("bluetoothctl", &["--timeout", "5", "scan", "on"]).map(|_| ())
}

pub fn bt_connect(address: &str) -> Result<(), String> {
    run_cmd("bluetoothctl", &["connect", address]).map(|_| ())
}

pub fn bt_disconnect(address: &str) -> Result<(), String> {
    run_cmd("bluetoothctl", &["disconnect", address]).map(|_| ())
}

pub fn bt_pair_and_connect(address: &str) -> Result<(), String> {
    let _ = run_cmd("bluetoothctl", &["pair", address])?;
    run_cmd("bluetoothctl", &["connect", address]).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_nmcli_escaped_colon() {
        let line = r"yes:My\:Home\:WiFi:82:WPA2";
        assert_eq!(
            split_nmcli_line(line),
            vec!["yes", "My:Home:WiFi", "82", "WPA2"]
        );
    }

    #[test]
    fn test_parse_bt_addrs() {
        let sample = "Device F8:54:F6:11:22:33 ZEB-K5000MW\nDevice AA:BB:CC:DD:EE:FF Buds\n";
        let set = parse_bt_addrs(sample);
        assert!(set.contains("F8:54:F6:11:22:33"));
        assert!(set.contains("AA:BB:CC:DD:EE:FF"));
        assert_eq!(set.len(), 2);
    }
}
