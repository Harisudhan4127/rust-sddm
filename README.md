# Rust SDDM (Rust / GTK4)

A custom **Rust + GTK4** login screen greeter featuring:
- Live **Wi-Fi & Ethernet** status pill + interactive popover (connectivity check, scan, On/Off toggle, connect/disconnect, inline password box)
- Live **Bluetooth** status pill + interactive popover (controller status, rfkill unblock, 5s scan, paired/nearby device list, battery %, connect/disconnect/pair)
- Persistent top-left **System Info** pill read live from `/etc/hostname`, `/etc/os-release`, and Plasma version
- Smooth **Lock Screen → Login Screen** transition with clock/date, `~/.face` avatar, Caps Lock warning, session picker, and power menu
- Full **`greetd` IPC** support (`GREETD_SOCK`) with safe desktop **Preview Mode** when `GREETD_SOCK` is not set

> Note: SDDM only runs QML themes and remains completely untouched. This Rust greeter runs standalone for preview or via `greetd` if you ever choose to replace SDDM.

## Build & Run

```bash
cd /home/harisudhan/Driver/rust-sddm
cargo build --release --offline
./target/release/rust-sddm --preview
# Optional flags:
#   --login       open directly on the login screen
#   --fullscreen  launch fullscreen (automatic under greetd)
```

## Optional: Use as System Login Screen via `greetd`

Only if you want to switch from SDDM to `greetd`:

```bash
sudo apt install greetd
sudo install -m 0755 target/release/rust-sddm /usr/local/bin/rust-sddm
sudo mkdir -p /usr/share/rust-sddm
sudo cp assets/smoky.jpg /usr/share/rust-sddm/
```

Then configure `/etc/greetd/config.toml` to launch `rust-sddm` under a Wayland compositor (such as `cage` or `kwin_wayland`) and switch display managers (`sudo systemctl disable sddm && sudo systemctl enable greetd`).
