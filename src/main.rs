mod connectivity;
mod greetd;
mod style;
mod sysinfo;
mod ui;

use std::env;

use gtk4::prelude::*;
use gtk4::Application;

const APP_ID: &str = "in.harisudhan.rust-sddm";

fn run_check() {
    let sys = sysinfo::SystemInfo::collect();
    let snap = connectivity::ConnectivitySnapshot::collect();

    println!("=== System Info ===");
    println!("Hostname: {}", sys.hostname);
    println!("Subtitle: {}", sys.subtitle());
    println!("Kernel:   {}", sys.kernel);
    println!(
        "Users:    {}",
        sys.users
            .iter()
            .map(|u| format!("{} ({}, avatar={})", u.username, u.real_name, u.avatar.is_some()))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!(
        "Sessions: {}",
        sys.sessions
            .iter()
            .map(|s| s.display_label())
            .collect::<Vec<_>>()
            .join(", ")
    );

    println!("\n=== Network ===");
    let net = &snap.network;
    println!("Wi-Fi adapter: {} (hw_enabled={}, enabled={})", net.has_wifi_adapter, net.wifi_hw_enabled, net.wifi_enabled);
    println!("Ethernet:      {} ({})", net.wired_connected, net.wired_name);
    println!("Active Wi-Fi:  {:?} ({:?}%)", net.active_wifi_ssid, net.active_wifi_signal);
    println!("Internet:      {:?}", net.internet);
    println!("Wi-Fi list:    {} network(s)", net.networks.len());
    for n in &net.networks {
        println!(
            "  - {} [{}%] {} active={} saved={}",
            n.ssid,
            n.signal,
            if n.is_secured() { &n.security } else { "Open" },
            n.active,
            n.saved
        );
    }
    if let Some(ref e) = net.error {
        println!("Network error: {e}");
    }

    println!("\n=== Bluetooth ===");
    let bt = &snap.bluetooth;
    println!(
        "Adapter:  {} (name={:?}, addr={}, powered={}, blocked={}, discovering={})",
        bt.has_adapter, bt.adapter_name, bt.adapter_address, bt.powered, bt.blocked, bt.discovering
    );
    println!("Devices:  {} device(s)", bt.devices.len());
    for d in &bt.devices {
        println!(
            "  - {} ({}) paired={} connected={} battery={:?}",
            d.name, d.address, d.paired, d.connected, d.battery
        );
    }
    if let Some(ref e) = bt.error {
        println!("BT error: {e}");
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--check") {
        run_check();
        return;
    }

    let fullscreen = args.iter().any(|a| a == "--fullscreen") || greetd::has_greetd_socket();
    let skip_lock = args.iter().any(|a| a == "--login");

    let app = Application::builder()
        .application_id(APP_ID)
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(move |app| {
        ui::build_ui(app, fullscreen, skip_lock);
    });

    // Pass empty argv so GTK doesn't reject our custom flags (--fullscreen, --login, --preview)
    let empty: [&str; 0] = [];
    app.run_with_args(&empty);
}
