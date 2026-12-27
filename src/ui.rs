use std::cell::RefCell;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, DropDown,
    EventControllerKey, GestureClick, Image, Label, MenuButton, Orientation, Overlay,
    PasswordEntry, Picture, Popover, ScrolledWindow, Spinner, Stack, StackTransitionType,
    StringList, Switch,
};

use crate::connectivity::{
    self, BluetoothSnapshot, ConnectivitySnapshot, InternetState, NetworkSnapshot,
};
use crate::greetd::{self, AuthOutcome};
use crate::style;
use crate::sysinfo::SystemInfo;

enum UiEvent {
    Snapshot(ConnectivitySnapshot),
    WifiActionResult(Result<(), String>),
    BtActionResult(Result<(), String>),
    AuthResult(AuthOutcome),
}

struct AppState {
    latest: ConnectivitySnapshot,
    wifi_error: Option<String>,
    bt_error: Option<String>,
    wifi_scanning: bool,
    bt_scanning: bool,
    password_prompt_ssid: Option<String>,
    ignore_wifi_switch: bool,
    ignore_bt_switch: bool,
}

#[derive(Clone)]
struct Widgets {
    wifi_btn: MenuButton,
    wifi_icon: Image,
    wifi_dot: GtkBox,
    wifi_label: Label,
    wifi_badge: Label,
    wifi_scan_btn: Button,
    wifi_switch: Switch,
    wifi_spinner: Spinner,
    wifi_summary_dot: GtkBox,
    wifi_summary_label: Label,
    wifi_eth_label: Label,
    wifi_error_box: Label,
    wifi_pw_box: GtkBox,
    wifi_pw_title: Label,
    wifi_pw_entry: PasswordEntry,
    wifi_list_box: GtkBox,
    wifi_empty_label: Label,

    bt_btn: MenuButton,
    bt_icon: Image,
    bt_dot: GtkBox,
    bt_label: Label,
    bt_badge: Label,
    bt_scan_btn: Button,
    bt_switch: Switch,
    bt_spinner: Spinner,
    bt_summary_dot: GtkBox,
    bt_summary_label: Label,
    bt_error_box: Label,
    bt_list_box: GtkBox,
    bt_empty_label: Label,
}

pub fn build_ui(app: &Application, fullscreen: bool, skip_lock: bool) {
    let provider = CssProvider::new();
    provider.load_from_string(style::CSS);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let sysinfo = Rc::new(SystemInfo::collect());
    let (tx, rx): (Sender<UiEvent>, Receiver<UiEvent>) = mpsc::channel();

    let state = Rc::new(RefCell::new(AppState {
        latest: ConnectivitySnapshot {
            network: NetworkSnapshot::default(),
            bluetooth: BluetoothSnapshot::default(),
        },
        wifi_error: None,
        bt_error: None,
        wifi_scanning: false,
        bt_scanning: false,
        password_prompt_ssid: None,
        ignore_wifi_switch: false,
        ignore_bt_switch: false,
    }));

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Rust SDDM")
        .default_width(1280)
        .default_height(720)
        .build();
    window.set_size_request(760, 520);

    if fullscreen {
        window.fullscreen();
    }

    // Root overlay: background image -> scrim -> content stack -> persistent top bar
    let root_overlay = Overlay::new();
    root_overlay.set_hexpand(true);
    root_overlay.set_vexpand(true);

    if let Some(bg_path) = find_background() {
        let pic = Picture::for_filename(bg_path);
        pic.set_content_fit(gtk4::ContentFit::Cover);
        pic.set_hexpand(true);
        pic.set_vexpand(true);
        root_overlay.set_child(Some(&pic));
    } else {
        let fallback = GtkBox::new(Orientation::Vertical, 0);
        fallback.set_hexpand(true);
        fallback.set_vexpand(true);
        root_overlay.set_child(Some(&fallback));
    }

    let scrim = GtkBox::new(Orientation::Vertical, 0);
    scrim.add_css_class("scrim");
    scrim.set_hexpand(true);
    scrim.set_vexpand(true);
    root_overlay.add_overlay(&scrim);

    // Center Stack: Lock Screen <-> Login Screen
    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::Crossfade);
    stack.set_transition_duration(220);
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    // --- Lock screen page ---
    let lock_page = GtkBox::new(Orientation::Vertical, 0);
    lock_page.set_hexpand(true);
    lock_page.set_vexpand(true);
    lock_page.set_halign(Align::Fill);
    lock_page.set_valign(Align::Fill);

    let clock_box = GtkBox::new(Orientation::Vertical, 2);
    clock_box.set_halign(Align::Center);
    clock_box.set_valign(Align::Start);
    clock_box.set_margin_top(110);

    let clock_label = Label::new(Some("00:00"));
    clock_label.add_css_class("lock-clock");
    let date_label = Label::new(Some(""));
    date_label.add_css_class("lock-date");

    clock_box.append(&clock_label);
    clock_box.append(&date_label);

    let spacer = GtkBox::new(Orientation::Vertical, 0);
    spacer.set_vexpand(true);

    let hint_box = GtkBox::new(Orientation::Horizontal, 8);
    hint_box.add_css_class("hint-pill");
    hint_box.set_halign(Align::Center);
    hint_box.set_valign(Align::End);
    hint_box.set_margin_bottom(48);
    let hint_icon = Image::from_icon_name("go-next-symbolic");
    hint_icon.set_pixel_size(15);
    hint_icon.set_valign(Align::Center);
    let hint_label = Label::new(Some("Click or press any key to unlock"));
    hint_label.add_css_class("lock-hint");
    hint_box.append(&hint_label);
    hint_box.append(&hint_icon);

    lock_page.append(&clock_box);
    lock_page.append(&spacer);
    lock_page.append(&hint_box);

    // --- Login screen page ---
    let login_overlay = Overlay::new();
    login_overlay.set_hexpand(true);
    login_overlay.set_vexpand(true);

    let login_scrim = GtkBox::new(Orientation::Vertical, 0);
    login_scrim.add_css_class("login-scrim");
    login_scrim.set_hexpand(true);
    login_scrim.set_vexpand(true);
    login_overlay.set_child(Some(&login_scrim));

    let login_center = GtkBox::new(Orientation::Vertical, 12);
    login_center.set_halign(Align::Center);
    login_center.set_valign(Align::Center);

    let default_user = sysinfo.users.first().cloned();
    let selected_user_index = Rc::new(std::cell::Cell::new(0u32));
    let auth_busy = Rc::new(std::cell::Cell::new(false));

    let avatar_frame = GtkBox::new(Orientation::Vertical, 0);
    avatar_frame.add_css_class("avatar-frame");
    avatar_frame.set_size_request(80, 80);
    avatar_frame.set_halign(Align::Center);
    avatar_frame.set_valign(Align::Center);
    avatar_frame.set_overflow(gtk4::Overflow::Hidden);

    let avatar_content = GtkBox::new(Orientation::Vertical, 0);
    avatar_content.set_halign(Align::Fill);
    avatar_content.set_valign(Align::Fill);
    avatar_content.set_vexpand(true);
    avatar_content.set_hexpand(true);
    update_avatar(
        &avatar_content,
        default_user.as_ref().and_then(|u| u.avatar.as_ref()),
        default_user
            .as_ref()
            .map(|u| u.real_name.as_str())
            .unwrap_or("H"),
    );
    avatar_frame.append(&avatar_content);

    let user_name_label = Label::new(Some(
        default_user
            .as_ref()
            .map(|u| u.real_name.as_str())
            .unwrap_or("Harisudhan"),
    ));
    user_name_label.add_css_class("user-name");

    let user_handle_label = Label::new(Some(
        &default_user
            .as_ref()
            .map(|u| format!("{}@{}", u.username, sysinfo.hostname))
            .unwrap_or_else(|| format!("harisudhan@{}", sysinfo.hostname)),
    ));
    user_handle_label.add_css_class("user-handle");

    // User selector (supports dynamic user selection when multiple users exist)
    let user_labels: Vec<String> = if sysinfo.users.is_empty() {
        vec!["harisudhan".to_string()]
    } else {
        sysinfo
            .users
            .iter()
            .map(|u| format!("{} ({})", u.real_name, u.username))
            .collect()
    };
    let user_label_refs: Vec<&str> = user_labels.iter().map(|s| s.as_str()).collect();
    let user_model = StringList::new(&user_label_refs);
    let user_dropdown = DropDown::new(Some(user_model), None::<gtk4::Expression>);
    user_dropdown.set_selected(0);
    user_dropdown.set_halign(Align::Center);
    user_dropdown.set_tooltip_text(Some("Select user"));
    user_dropdown.set_visible(!sysinfo.users.is_empty());

    let pw_row = GtkBox::new(Orientation::Horizontal, 8);
    pw_row.set_halign(Align::Center);

    let pw_entry = PasswordEntry::new();
    pw_entry.add_css_class("password-input");
    pw_entry.set_show_peek_icon(true);
    pw_entry.set_placeholder_text(Some("Password"));

    let login_btn = Button::from_icon_name("go-next-symbolic");
    login_btn.add_css_class("login-btn");
    login_btn.set_tooltip_text(Some("Sign in"));

    pw_row.append(&pw_entry);
    pw_row.append(&login_btn);

    let auth_spinner = Spinner::new();
    auth_spinner.set_visible(false);
    auth_spinner.set_halign(Align::Center);

    let caps_label = Label::new(Some("Caps Lock is on"));
    caps_label.add_css_class("caps-warn");
    caps_label.set_visible(false);

    let auth_msg = Label::new(None);
    auth_msg.set_wrap(true);
    auth_msg.set_max_width_chars(44);
    auth_msg.set_justify(gtk4::Justification::Center);
    auth_msg.set_visible(false);

    let mode_hint = if greetd::has_greetd_socket() {
        Label::new(Some(""))
    } else {
        let l = Label::new(Some("Preview mode · Press Esc to return to clock"));
        l.add_css_class("pop-small");
        l
    };

    login_center.append(&avatar_frame);
    login_center.append(&user_name_label);
    login_center.append(&user_handle_label);
    login_center.append(&user_dropdown);
    login_center.append(&pw_row);
    login_center.append(&auth_spinner);
    login_center.append(&caps_label);
    login_center.append(&auth_msg);
    if !greetd::has_greetd_socket() {
        login_center.append(&mode_hint);
    }

    login_overlay.add_overlay(&login_center);

    // Update avatar/name/handle when the selected user changes
    {
        let sys_c = sysinfo.clone();
        let selected = selected_user_index.clone();
        let avatar_content_c = avatar_content.clone();
        let name_c = user_name_label.clone();
        let handle_c = user_handle_label.clone();
        let pw_c = pw_entry.clone();
        let msg_c = auth_msg.clone();
        user_dropdown.connect_selected_notify(move |dd| {
            let idx = dd.selected();
            selected.set(idx);
            if let Some(user) = sys_c.users.get(idx as usize) {
                update_avatar(&avatar_content_c, user.avatar.as_ref(), &user.real_name);
                name_c.set_text(&user.real_name);
                handle_c.set_text(&format!("{}@{}", user.username, sys_c.hostname));
            } else {
                name_c.set_text("Harisudhan");
                handle_c.set_text(&format!("harisudhan@{}", sys_c.hostname));
            }
            pw_c.set_text("");
            msg_c.remove_css_class("auth-msg-error");
            msg_c.remove_css_class("auth-msg-ok");
            msg_c.set_visible(false);
            msg_c.set_text("");
        });
    }

    // Bottom bar on login page: Session selector (left) + Power menu (right)
    let session_labels: Vec<String> = sysinfo.sessions.iter().map(|s| s.display_label()).collect();
    let session_names: Vec<&str> = session_labels.iter().map(|s| s.as_str()).collect();
    let session_model = StringList::new(&session_names);
    let session_dropdown = DropDown::new(Some(session_model), None::<gtk4::Expression>);
    session_dropdown.set_selected(0);
    session_dropdown.set_halign(Align::Start);
    session_dropdown.set_valign(Align::End);
    session_dropdown.set_margin_start(32);
    session_dropdown.set_margin_bottom(28);
    login_overlay.add_overlay(&session_dropdown);

    let power_btn = MenuButton::new();
    power_btn.set_icon_name("system-shutdown-symbolic");
    power_btn.add_css_class("glass-pill");
    power_btn.set_tooltip_text(Some("Power options"));
    power_btn.set_halign(Align::End);
    power_btn.set_valign(Align::End);
    power_btn.set_margin_end(32);
    power_btn.set_margin_bottom(28);

    let power_pop = Popover::new();
    let power_box = GtkBox::new(Orientation::Vertical, 4);
    power_box.set_width_request(150);
    for (label, icon, action) in [
        ("Suspend", "media-playback-pause-symbolic", "suspend"),
        ("Reboot", "system-reboot-symbolic", "reboot"),
        ("Shut Down", "system-shutdown-symbolic", "poweroff"),
    ] {
        let b = icon_row_button(icon, label);
        let auth_msg_c = auth_msg.clone();
        let pop_c = power_pop.clone();
        b.connect_clicked(move |_| {
            pop_c.popdown();
            if greetd::has_greetd_socket() {
                let _ = Command::new("systemctl").arg(action).spawn();
            } else {
                auth_msg_c.remove_css_class("auth-msg-error");
                auth_msg_c.add_css_class("auth-msg-ok");
                auth_msg_c.set_text(&format!(
                    "Preview mode: power action \"{action}\" skipped."
                ));
                auth_msg_c.set_visible(true);
            }
        });
        power_box.append(&b);
    }
    power_pop.set_child(Some(&power_box));
    power_btn.set_popover(Some(&power_pop));
    login_overlay.add_overlay(&power_btn);

    stack.add_named(&lock_page, Some("lock"));
    stack.add_named(&login_overlay, Some("login"));
    stack.set_visible_child_name(if skip_lock { "login" } else { "lock" });
    root_overlay.add_overlay(&stack);

    // --- Persistent Top Bar (visible on BOTH Lock and Login screens) ---
    let sys_pill = GtkBox::new(Orientation::Vertical, 1);
    sys_pill.add_css_class("glass-pill");
    sys_pill.set_halign(Align::Start);
    sys_pill.set_valign(Align::Start);
    sys_pill.set_margin_top(26);
    sys_pill.set_margin_start(32);

    let title_text = default_user
        .as_ref()
        .map(|u| u.real_name.clone())
        .unwrap_or_else(|| "Harisudhan".to_string());
    let sys_title = Label::new(Some(&title_text));
    sys_title.add_css_class("sys-title");
    sys_title.set_halign(Align::Start);

    let sys_subtitle = Label::new(Some(&sysinfo.subtitle()));
    sys_subtitle.add_css_class("sys-subtitle");
    sys_subtitle.set_halign(Align::Start);
    sys_subtitle.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    sys_subtitle.set_max_width_chars(44);

    sys_pill.append(&sys_title);
    sys_pill.append(&sys_subtitle);
    root_overlay.add_overlay(&sys_pill);

    // Top-right connectivity controls
    let top_right = GtkBox::new(Orientation::Horizontal, 10);
    top_right.set_halign(Align::End);
    top_right.set_valign(Align::Start);
    top_right.set_margin_top(26);
    top_right.set_margin_end(32);

    // Wi-Fi / Network pill & popover
    let wifi_btn = MenuButton::new();
    wifi_btn.add_css_class("glass-pill");
    let wifi_btn_row = GtkBox::new(Orientation::Horizontal, 7);
    let wifi_icon = Image::from_icon_name("network-wireless-offline-symbolic");
    wifi_icon.set_pixel_size(16);
    wifi_icon.set_valign(Align::Center);
    let wifi_dot = make_dot("dot-amber");
    let wifi_label = Label::new(Some("Checking..."));
    wifi_label.add_css_class("pill-label");
    wifi_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    wifi_label.set_max_width_chars(18);
    wifi_btn_row.append(&wifi_icon);
    wifi_btn_row.append(&wifi_dot);
    wifi_btn_row.append(&wifi_label);
    wifi_btn.set_child(Some(&wifi_btn_row));
    wifi_btn.set_tooltip_text(Some("Checking network connectivity..."));

    let wifi_pop = Popover::new();
    wifi_pop.set_has_arrow(true);
    wifi_pop.set_halign(Align::End);
    let wifi_col = GtkBox::new(Orientation::Vertical, 9);
    wifi_col.set_width_request(320);

    let wifi_hdr = GtkBox::new(Orientation::Horizontal, 8);
    let wifi_hdr_title = Label::new(Some("Wi-Fi & Network"));
    wifi_hdr_title.add_css_class("pop-title");
    let wifi_badge = Label::new(Some("..."));
    wifi_badge.add_css_class("pop-badge");
    let wifi_hdr_spacer = GtkBox::new(Orientation::Horizontal, 0);
    wifi_hdr_spacer.set_hexpand(true);
    let wifi_spinner = Spinner::new();
    wifi_spinner.set_visible(false);
    let wifi_scan_btn = Button::from_icon_name("view-refresh-symbolic");
    wifi_scan_btn.add_css_class("pop-icon-btn");
    wifi_scan_btn.set_tooltip_text(Some("Scan for Wi-Fi networks"));
    let wifi_switch = Switch::new();
    wifi_switch.set_valign(Align::Center);

    wifi_hdr.append(&wifi_hdr_title);
    wifi_hdr.append(&wifi_badge);
    wifi_hdr.append(&wifi_hdr_spacer);
    wifi_hdr.append(&wifi_spinner);
    wifi_hdr.append(&wifi_scan_btn);
    wifi_hdr.append(&wifi_switch);

    let wifi_summary = GtkBox::new(Orientation::Vertical, 3);
    wifi_summary.add_css_class("pop-card");
    let wifi_sum_row = GtkBox::new(Orientation::Horizontal, 7);
    let wifi_summary_dot = make_dot("dot-amber");
    let wifi_summary_label = Label::new(Some("Checking connectivity..."));
    wifi_summary_label.add_css_class("pill-label");
    wifi_summary_label.set_halign(Align::Start);
    wifi_sum_row.append(&wifi_summary_dot);
    wifi_sum_row.append(&wifi_summary_label);
    let wifi_eth_label = Label::new(None);
    wifi_eth_label.add_css_class("pop-small");
    wifi_eth_label.set_halign(Align::Start);
    wifi_eth_label.set_visible(false);
    wifi_summary.append(&wifi_sum_row);
    wifi_summary.append(&wifi_eth_label);

    let wifi_error_box = Label::new(None);
    wifi_error_box.add_css_class("pop-error");
    wifi_error_box.set_wrap(true);
    wifi_error_box.set_max_width_chars(38);
    wifi_error_box.set_halign(Align::Fill);
    wifi_error_box.set_xalign(0.0);
    wifi_error_box.set_visible(false);

    // Inline Wi-Fi password box
    let wifi_pw_box = GtkBox::new(Orientation::Vertical, 6);
    wifi_pw_box.add_css_class("pop-card");
    wifi_pw_box.set_visible(false);
    let wifi_pw_title = Label::new(Some("Password"));
    wifi_pw_title.add_css_class("pill-label");
    wifi_pw_title.set_halign(Align::Start);
    let wifi_pw_entry = PasswordEntry::new();
    wifi_pw_entry.add_css_class("wifi-pw-input");
    wifi_pw_entry.set_show_peek_icon(true);
    let wifi_pw_btns = GtkBox::new(Orientation::Horizontal, 6);
    wifi_pw_btns.set_halign(Align::End);
    let wifi_pw_cancel = Button::with_label("Cancel");
    wifi_pw_cancel.add_css_class("ghost-btn");
    let wifi_pw_connect = Button::with_label("Connect");
    wifi_pw_connect.add_css_class("accent-btn");
    wifi_pw_btns.append(&wifi_pw_cancel);
    wifi_pw_btns.append(&wifi_pw_connect);
    wifi_pw_box.append(&wifi_pw_title);
    wifi_pw_box.append(&wifi_pw_entry);
    wifi_pw_box.append(&wifi_pw_btns);

    let wifi_list_box = GtkBox::new(Orientation::Vertical, 3);
    let wifi_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .propagate_natural_height(true)
        .max_content_height(240)
        .child(&wifi_list_box)
        .build();

    let wifi_empty_label = Label::new(Some("Checking Wi-Fi networks..."));
    wifi_empty_label.add_css_class("pop-muted");
    wifi_empty_label.set_wrap(true);
    wifi_empty_label.set_justify(gtk4::Justification::Center);

    wifi_col.append(&wifi_hdr);
    wifi_col.append(&wifi_summary);
    wifi_col.append(&wifi_error_box);
    wifi_col.append(&wifi_pw_box);
    wifi_col.append(&wifi_scroll);
    wifi_col.append(&wifi_empty_label);
    wifi_pop.set_child(Some(&wifi_col));
    wifi_btn.set_popover(Some(&wifi_pop));

    // Bluetooth pill & popover
    let bt_btn = MenuButton::new();
    bt_btn.add_css_class("glass-pill");
    let bt_btn_row = GtkBox::new(Orientation::Horizontal, 7);
    let bt_icon = Image::from_icon_name("bluetooth-disabled-symbolic");
    bt_icon.set_pixel_size(16);
    bt_icon.set_valign(Align::Center);
    let bt_dot = make_dot("dot-amber");
    let bt_label = Label::new(Some("BT..."));
    bt_label.add_css_class("pill-label");
    bt_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    bt_label.set_max_width_chars(18);
    bt_btn_row.append(&bt_icon);
    bt_btn_row.append(&bt_dot);
    bt_btn_row.append(&bt_label);
    bt_btn.set_child(Some(&bt_btn_row));
    bt_btn.set_tooltip_text(Some("Checking Bluetooth status..."));

    let bt_pop = Popover::new();
    bt_pop.set_has_arrow(true);
    bt_pop.set_halign(Align::End);
    let bt_col = GtkBox::new(Orientation::Vertical, 9);
    bt_col.set_width_request(320);

    let bt_hdr = GtkBox::new(Orientation::Horizontal, 8);
    let bt_hdr_title = Label::new(Some("Bluetooth"));
    bt_hdr_title.add_css_class("pop-title");
    let bt_badge = Label::new(Some("..."));
    bt_badge.add_css_class("pop-badge");
    let bt_hdr_spacer = GtkBox::new(Orientation::Horizontal, 0);
    bt_hdr_spacer.set_hexpand(true);
    let bt_spinner = Spinner::new();
    bt_spinner.set_visible(false);
    let bt_scan_btn = Button::from_icon_name("view-refresh-symbolic");
    bt_scan_btn.add_css_class("pop-icon-btn");
    bt_scan_btn.set_tooltip_text(Some("Scan for Bluetooth devices (5s)"));
    let bt_switch = Switch::new();
    bt_switch.set_valign(Align::Center);

    bt_hdr.append(&bt_hdr_title);
    bt_hdr.append(&bt_badge);
    bt_hdr.append(&bt_hdr_spacer);
    bt_hdr.append(&bt_spinner);
    bt_hdr.append(&bt_scan_btn);
    bt_hdr.append(&bt_switch);

    let bt_summary = GtkBox::new(Orientation::Horizontal, 7);
    bt_summary.add_css_class("pop-card");
    let bt_summary_dot = make_dot("dot-amber");
    let bt_summary_label = Label::new(Some("Checking Bluetooth..."));
    bt_summary_label.add_css_class("pill-label");
    bt_summary_label.set_halign(Align::Start);
    bt_summary.append(&bt_summary_dot);
    bt_summary.append(&bt_summary_label);

    let bt_error_box = Label::new(None);
    bt_error_box.add_css_class("pop-error");
    bt_error_box.set_wrap(true);
    bt_error_box.set_max_width_chars(38);
    bt_error_box.set_xalign(0.0);
    bt_error_box.set_visible(false);

    let bt_list_box = GtkBox::new(Orientation::Vertical, 3);
    let bt_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .propagate_natural_height(true)
        .max_content_height(240)
        .child(&bt_list_box)
        .build();

    let bt_empty_label = Label::new(Some("Checking Bluetooth devices..."));
    bt_empty_label.add_css_class("pop-muted");
    bt_empty_label.set_wrap(true);
    bt_empty_label.set_justify(gtk4::Justification::Center);

    bt_col.append(&bt_hdr);
    bt_col.append(&bt_summary);
    bt_col.append(&bt_error_box);
    bt_col.append(&bt_scroll);
    bt_col.append(&bt_empty_label);
    bt_pop.set_child(Some(&bt_col));
    bt_btn.set_popover(Some(&bt_pop));

    top_right.append(&wifi_btn);
    top_right.append(&bt_btn);
    root_overlay.add_overlay(&top_right);

    window.set_child(Some(&root_overlay));

    let widgets = Widgets {
        wifi_btn: wifi_btn.clone(),
        wifi_icon,
        wifi_dot,
        wifi_label,
        wifi_badge,
        wifi_scan_btn: wifi_scan_btn.clone(),
        wifi_switch,
        wifi_spinner,
        wifi_summary_dot,
        wifi_summary_label,
        wifi_eth_label,
        wifi_error_box,
        wifi_pw_box: wifi_pw_box.clone(),
        wifi_pw_title,
        wifi_pw_entry: wifi_pw_entry.clone(),
        wifi_list_box,
        wifi_empty_label,
        bt_btn: bt_btn.clone(),
        bt_icon,
        bt_dot,
        bt_label,
        bt_badge,
        bt_scan_btn: bt_scan_btn.clone(),
        bt_switch,
        bt_spinner,
        bt_summary_dot,
        bt_summary_label,
        bt_error_box,
        bt_list_box,
        bt_empty_label,
    };

    // --- Wire Wi-Fi actions ---
    {
        let tx_c = tx.clone();
        let st_c = state.clone();
        widgets.wifi_switch.connect_state_set(move |_, enabled| {
            if st_c.borrow().ignore_wifi_switch {
                return glib::Propagation::Proceed;
            }
            st_c.borrow_mut().wifi_error = None;
            let tx2 = tx_c.clone();
            thread::spawn(move || {
                let res = connectivity::set_wifi_enabled(enabled);
                let _ = tx2.send(UiEvent::WifiActionResult(res));
                let _ = tx2.send(UiEvent::Snapshot(ConnectivitySnapshot::collect()));
            });
            glib::Propagation::Proceed
        });
    }

    {
        let tx_c = tx.clone();
        let st_c = state.clone();
        let w_c = widgets.clone();
        wifi_scan_btn.connect_clicked(move |_| {
            {
                let mut s = st_c.borrow_mut();
                s.wifi_error = None;
                s.wifi_scanning = true;
            }
            w_c.wifi_scan_btn.set_sensitive(false);
            w_c.wifi_spinner.set_visible(true);
            w_c.wifi_spinner.start();
            let tx2 = tx_c.clone();
            thread::spawn(move || {
                let res = connectivity::rescan_wifi();
                let _ = tx2.send(UiEvent::WifiActionResult(res));
                let _ = tx2.send(UiEvent::Snapshot(ConnectivitySnapshot::collect()));
            });
        });
    }

    {
        let st_c = state.clone();
        let w_c = widgets.clone();
        wifi_pw_cancel.connect_clicked(move |_| {
            st_c.borrow_mut().password_prompt_ssid = None;
            w_c.wifi_pw_entry.set_text("");
            w_c.wifi_pw_box.set_visible(false);
        });
    }

    let submit_wifi_pw = {
        let tx_c = tx.clone();
        let st_c = state.clone();
        let w_c = widgets.clone();
        Rc::new(move || {
            let ssid = {
                let mut s = st_c.borrow_mut();
                s.wifi_error = None;
                s.password_prompt_ssid.take()
            };
            let Some(ssid) = ssid else {
                return;
            };
            let pw = w_c.wifi_pw_entry.text().to_string();
            w_c.wifi_pw_entry.set_text("");
            w_c.wifi_pw_box.set_visible(false);
            w_c.wifi_spinner.set_visible(true);
            w_c.wifi_spinner.start();
            let tx2 = tx_c.clone();
            thread::spawn(move || {
                let res = connectivity::connect_wifi(&ssid, Some(&pw), false);
                let _ = tx2.send(UiEvent::WifiActionResult(res));
                let _ = tx2.send(UiEvent::Snapshot(ConnectivitySnapshot::collect()));
            });
        })
    };

    {
        let f = submit_wifi_pw.clone();
        wifi_pw_connect.connect_clicked(move |_| f());
    }
    {
        let f = submit_wifi_pw.clone();
        wifi_pw_entry.connect_activate(move |_| f());
    }

    // --- Wire Bluetooth actions ---
    {
        let tx_c = tx.clone();
        let st_c = state.clone();
        widgets.bt_switch.connect_state_set(move |_, enabled| {
            if st_c.borrow().ignore_bt_switch {
                return glib::Propagation::Proceed;
            }
            st_c.borrow_mut().bt_error = None;
            let tx2 = tx_c.clone();
            thread::spawn(move || {
                let res = connectivity::set_bluetooth_powered(enabled);
                let _ = tx2.send(UiEvent::BtActionResult(res));
                let _ = tx2.send(UiEvent::Snapshot(ConnectivitySnapshot::collect()));
            });
            glib::Propagation::Proceed
        });
    }

    {
        let tx_c = tx.clone();
        let st_c = state.clone();
        let w_c = widgets.clone();
        bt_scan_btn.connect_clicked(move |_| {
            {
                let mut s = st_c.borrow_mut();
                s.bt_error = None;
                s.bt_scanning = true;
            }
            w_c.bt_scan_btn.set_sensitive(false);
            w_c.bt_spinner.set_visible(true);
            w_c.bt_spinner.start();
            let tx2 = tx_c.clone();
            thread::spawn(move || {
                let res = connectivity::scan_bluetooth_brief();
                let _ = tx2.send(UiEvent::BtActionResult(res));
                let _ = tx2.send(UiEvent::Snapshot(ConnectivitySnapshot::collect()));
            });
        });
    }

    // --- Lock screen click & key unlock ---
    {
        let stack_c = stack.clone();
        let pw_c = pw_entry.clone();
        let caps_c = caps_label.clone();
        let click = GestureClick::new();
        click.connect_pressed(move |_, _, _, _| {
            if stack_c.visible_child_name().as_deref() == Some("lock") {
                if let Some(display) = gdk::Display::default() {
                    if let Some(seat) = display.default_seat() {
                        if let Some(kb) = seat.keyboard() {
                            caps_c.set_visible(kb.is_caps_locked());
                        }
                    }
                }
                stack_c.set_visible_child_name("login");
                pw_c.grab_focus();
            }
        });
        lock_page.add_controller(click);
    }

    {
        let stack_c = stack.clone();
        let pw_c = pw_entry.clone();
        let caps_c = caps_label.clone();
        let wp_c = wifi_pop.clone();
        let bp_c = bt_pop.clone();
        let pp_c = power_pop.clone();
        let key_ctrl = EventControllerKey::new();
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            if wp_c.is_visible() || bp_c.is_visible() || pp_c.is_visible() {
                return glib::Propagation::Proceed;
            }
            if key == gdk::Key::Caps_Lock {
                if let Some(display) = gdk::Display::default() {
                    if let Some(seat) = display.default_seat() {
                        if let Some(kb) = seat.keyboard() {
                            caps_c.set_visible(!kb.is_caps_locked());
                        }
                    }
                }
                return glib::Propagation::Proceed;
            }
            if stack_c.visible_child_name().as_deref() == Some("lock") {
                if let Some(display) = gdk::Display::default() {
                    if let Some(seat) = display.default_seat() {
                        if let Some(kb) = seat.keyboard() {
                            caps_c.set_visible(kb.is_caps_locked());
                        }
                    }
                }
                stack_c.set_visible_child_name("login");
                pw_c.grab_focus();
                return glib::Propagation::Stop;
            }
            if key == gdk::Key::Escape && stack_c.visible_child_name().as_deref() == Some("login") {
                pw_c.set_text("");
                caps_c.set_visible(false);
                stack_c.set_visible_child_name("lock");
                return glib::Propagation::Stop;
            }
            // Update caps lock indicator while typing on login screen
            if stack_c.visible_child_name().as_deref() == Some("login") {
                if let Some(display) = gdk::Display::default() {
                    if let Some(seat) = display.default_seat() {
                        if let Some(kb) = seat.keyboard() {
                            caps_c.set_visible(kb.is_caps_locked());
                        }
                    }
                }
            }
            glib::Propagation::Proceed
        });
        window.add_controller(key_ctrl);
    }

    // --- Wire Login action ---
    let do_login = {
        let tx_c = tx.clone();
        let sys_c = sysinfo.clone();
        let pw_c = pw_entry.clone();
        let btn_c = login_btn.clone();
        let sp_c = auth_spinner.clone();
        let msg_c = auth_msg.clone();
        let sd_c = session_dropdown.clone();
        let selected_user = selected_user_index.clone();
        let busy = auth_busy.clone();
        Rc::new(move || {
            if busy.get() {
                return;
            }
            busy.set(true);

            let username = sys_c
                .users
                .get(selected_user.get() as usize)
                .map(|u| u.username.clone())
                .or_else(|| sys_c.users.first().map(|u| u.username.clone()))
                .unwrap_or_else(|| "harisudhan".to_string());
            let session_exec = sys_c
                .sessions
                .get(sd_c.selected() as usize)
                .map(|s| s.exec.clone())
                .unwrap_or_else(|| "/usr/bin/startplasma-wayland".to_string());
            let password = pw_c.text().to_string();

            pw_c.set_sensitive(false);
            btn_c.set_sensitive(false);
            sp_c.set_visible(true);
            sp_c.start();
            msg_c.remove_css_class("auth-msg-error");
            msg_c.remove_css_class("auth-msg-ok");
            msg_c.set_visible(false);
            msg_c.set_text("");

            let tx2 = tx_c.clone();
            thread::spawn(move || {
                let outcome = greetd::authenticate_and_start(&username, &password, &session_exec);
                let _ = tx2.send(UiEvent::AuthResult(outcome));
            });
        })
    };

    {
        let f = do_login.clone();
        login_btn.connect_clicked(move |_| f());
    }
    {
        let f = do_login.clone();
        pw_entry.connect_activate(move |_| f());
    }

    // --- Clock timer (every 1s) ---
    let update_clock = {
        let cl = clock_label.clone();
        let dl = date_label.clone();
        move || {
            if let Ok(now) = glib::DateTime::now_local() {
                if let Ok(t) = now.format("%H:%M") {
                    cl.set_text(&t);
                }
                if let Ok(d) = now.format("%A, %B %d, %Y") {
                    dl.set_text(&d);
                }
            }
        }
    };
    update_clock();
    glib::timeout_add_local(Duration::from_secs(1), move || {
        update_clock();
        glib::ControlFlow::Continue
    });

    // --- Background connectivity polling (initial + every 6s) ---
    let spawn_poll = {
        let tx_c = tx.clone();
        move || {
            let tx2 = tx_c.clone();
            thread::spawn(move || {
                let _ = tx2.send(UiEvent::Snapshot(ConnectivitySnapshot::collect()));
            });
        }
    };
    spawn_poll();
    glib::timeout_add_local(Duration::from_secs(6), move || {
        spawn_poll();
        glib::ControlFlow::Continue
    });

    // --- Drain background events onto GTK main thread ---
    {
        let st_c = state.clone();
        let w_c = widgets.clone();
        let tx_c = tx.clone();
        let pw_c = pw_entry.clone();
        let btn_c = login_btn.clone();
        let sp_c = auth_spinner.clone();
        let msg_c = auth_msg.clone();
        let win_c = window.clone();
        let busy_c = auth_busy.clone();

        glib::timeout_add_local(Duration::from_millis(80), move || {
            while let Ok(evt) = rx.try_recv() {
                match evt {
                    UiEvent::Snapshot(snap) => {
                        {
                            let mut s = st_c.borrow_mut();
                            s.latest = snap;
                            s.wifi_scanning = false;
                            s.bt_scanning = false;
                        }
                        w_c.wifi_spinner.stop();
                        w_c.wifi_spinner.set_visible(false);
                        w_c.bt_spinner.stop();
                        w_c.bt_spinner.set_visible(false);
                        render_connectivity(&w_c, &st_c, &tx_c);
                    }
                    UiEvent::WifiActionResult(res) => {
                        if let Err(e) = res {
                            st_c.borrow_mut().wifi_error = Some(e);
                        }
                        st_c.borrow_mut().wifi_scanning = false;
                        w_c.wifi_spinner.stop();
                        w_c.wifi_spinner.set_visible(false);
                        render_connectivity(&w_c, &st_c, &tx_c);
                    }
                    UiEvent::BtActionResult(res) => {
                        if let Err(e) = res {
                            st_c.borrow_mut().bt_error = Some(e);
                        }
                        st_c.borrow_mut().bt_scanning = false;
                        w_c.bt_spinner.stop();
                        w_c.bt_spinner.set_visible(false);
                        render_connectivity(&w_c, &st_c, &tx_c);
                    }
                    UiEvent::AuthResult(outcome) => {
                        busy_c.set(false);
                        sp_c.stop();
                        sp_c.set_visible(false);
                        pw_c.set_sensitive(true);
                        btn_c.set_sensitive(true);
                        match outcome {
                            AuthOutcome::Authenticated => {
                                win_c.close();
                            }
                            AuthOutcome::Failed(err) => {
                                pw_c.set_text("");
                                msg_c.remove_css_class("auth-msg-ok");
                                msg_c.add_css_class("auth-msg-error");
                                msg_c.set_text(&err);
                                msg_c.set_visible(true);
                                pw_c.grab_focus();
                            }
                            AuthOutcome::PreviewSuccess(info) => {
                                pw_c.set_text("");
                                msg_c.remove_css_class("auth-msg-error");
                                msg_c.add_css_class("auth-msg-ok");
                                msg_c.set_text(&info);
                                msg_c.set_visible(true);
                            }
                        }
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    }

    if skip_lock {
        pw_entry.grab_focus();
    }
    window.present();
}

fn find_background() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/smoky.jpg"),
        PathBuf::from("/usr/share/harisudhan-greeter/smoky.jpg"),
        PathBuf::from("/home/harisudhan/Driver/SilentSDDM/backgrounds/smoky.jpg"),
    ];
    candidates.into_iter().find(|p| p.exists())
}

fn make_dot(css_class: &str) -> GtkBox {
    let dot = GtkBox::new(Orientation::Horizontal, 0);
    dot.add_css_class("status-dot");
    dot.add_css_class(css_class);
    dot.set_valign(Align::Center);
    dot
}

fn set_dot_class(dot: &GtkBox, color_class: &str) {
    for c in ["dot-green", "dot-amber", "dot-blue", "dot-red"] {
        dot.remove_css_class(c);
    }
    dot.add_css_class(color_class);
}

fn icon_row_button(icon_name: &str, text: &str) -> Button {
    let b = Button::new();
    b.add_css_class("net-row");
    let row = GtkBox::new(Orientation::Horizontal, 8);
    let icon = Image::from_icon_name(icon_name);
    icon.set_pixel_size(15);
    icon.set_valign(Align::Center);
    let label = Label::new(Some(text));
    label.add_css_class("pill-label");
    row.append(&icon);
    row.append(&label);
    b.set_child(Some(&row));
    b
}

fn update_avatar(container: &GtkBox, path: Option<&PathBuf>, real_name: &str) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
    if let Some(p) = path {
        let pic = Picture::for_filename(p);
        pic.add_css_class("avatar-pic");
        pic.set_content_fit(gtk4::ContentFit::Cover);
        pic.set_can_shrink(true);
        pic.set_halign(Align::Fill);
        pic.set_valign(Align::Fill);
        pic.set_hexpand(true);
        pic.set_vexpand(true);
        // Fixed request keeps the avatar from expanding to the image's natural size.
        pic.set_size_request(80, 80);
        container.append(&pic);
    } else {
        let initial = real_name
            .chars()
            .next()
            .unwrap_or('H')
            .to_uppercase()
            .to_string();
        let l = Label::new(Some(&initial));
        l.add_css_class("avatar-initials");
        l.set_halign(Align::Center);
        l.set_valign(Align::Center);
        l.set_hexpand(true);
        l.set_vexpand(true);
        container.append(&l);
    }
}

fn clear_box(b: &GtkBox) {
    while let Some(child) = b.first_child() {
        b.remove(&child);
    }
}

fn wifi_icon_for(net: &NetworkSnapshot) -> &'static str {
    if net.wired_connected && net.active_wifi_ssid.is_none() {
        return "network-wired-symbolic";
    }
    if !net.has_wifi_adapter || !net.wifi_enabled {
        return "network-wireless-offline-symbolic";
    }
    match net.active_wifi_signal {
        Some(s) if s >= 75 => "network-wireless-signal-excellent-symbolic",
        Some(s) if s >= 50 => "network-wireless-signal-good-symbolic",
        Some(s) if s >= 25 => "network-wireless-signal-ok-symbolic",
        Some(_) => "network-wireless-signal-weak-symbolic",
        None => "network-wireless-symbolic",
    }
}

fn render_connectivity(w: &Widgets, st: &Rc<RefCell<AppState>>, tx: &Sender<UiEvent>) {
    let (net, bt, wifi_err, bt_err) = {
        let s = st.borrow();
        (
            s.latest.network.clone(),
            s.latest.bluetooth.clone(),
            s.wifi_error.clone().or_else(|| s.latest.network.error.clone()),
            s.bt_error.clone().or_else(|| s.latest.bluetooth.error.clone()),
        )
    };

    // --- Network button & popover ---
    let any_conn = net.wired_connected || net.active_wifi_ssid.is_some();
    let dot_cls = match net.internet {
        InternetState::Full => "dot-green",
        InternetState::Limited | InternetState::Portal => "dot-amber",
        InternetState::None => "dot-red",
        InternetState::Unknown => {
            if any_conn {
                "dot-green"
            } else if net.has_wifi_adapter && net.wifi_enabled {
                "dot-amber"
            } else {
                "dot-red"
            }
        }
    };
    set_dot_class(&w.wifi_dot, dot_cls);
    set_dot_class(&w.wifi_summary_dot, dot_cls);
    w.wifi_icon.set_icon_name(Some(wifi_icon_for(&net)));

    let btn_txt = if let Some(ref ssid) = net.active_wifi_ssid {
        ssid.clone()
    } else if net.wired_connected {
        "Ethernet".to_string()
    } else if !net.has_wifi_adapter {
        "No Wi-Fi".to_string()
    } else if !net.wifi_hw_enabled {
        "HW Off".to_string()
    } else if !net.wifi_enabled {
        "Wi-Fi Off".to_string()
    } else {
        "Wi-Fi".to_string()
    };
    w.wifi_label.set_text(&btn_txt);

    let mut net_tip = Vec::new();
    if let Some(ref ssid) = net.active_wifi_ssid {
        if let Some(sig) = net.active_wifi_signal {
            net_tip.push(format!("Wi-Fi: {ssid} ({sig}%)"));
        } else {
            net_tip.push(format!("Wi-Fi: {ssid}"));
        }
    } else if !net.has_wifi_adapter {
        net_tip.push("Wi-Fi: No adapter detected".to_string());
    } else if !net.wifi_hw_enabled {
        net_tip.push("Wi-Fi: Hardware disabled".to_string());
    } else if !net.wifi_enabled {
        net_tip.push("Wi-Fi: Turned off".to_string());
    } else {
        net_tip.push("Wi-Fi: Disconnected".to_string());
    }
    if net.wired_connected {
        net_tip.push(format!("Ethernet: {}", net.wired_name));
    }
    net_tip.push(net.internet.label(any_conn).to_string());
    w.wifi_btn.set_tooltip_text(Some(&net_tip.join("\n")));
    let wifi_scanning = st.borrow().wifi_scanning;
    w.wifi_scan_btn
        .set_sensitive(net.has_wifi_adapter && net.wifi_hw_enabled && net.wifi_enabled && !wifi_scanning);

    let badge = if !net.has_wifi_adapter {
        "No Adapter"
    } else if !net.wifi_hw_enabled {
        "HW Off"
    } else if !net.wifi_enabled {
        "Off"
    } else if net.active_wifi_ssid.is_some() {
        "Connected"
    } else {
        "Disconnected"
    };
    w.wifi_badge.set_text(badge);
    w.wifi_summary_label.set_text(net.internet.label(any_conn));

    if net.wired_connected {
        w.wifi_eth_label
            .set_text(&format!("Ethernet: {}", net.wired_name));
        w.wifi_eth_label.set_visible(true);
    } else {
        w.wifi_eth_label.set_visible(false);
    }

    st.borrow_mut().ignore_wifi_switch = true;
    w.wifi_switch
        .set_sensitive(net.has_wifi_adapter && net.wifi_hw_enabled);
    w.wifi_switch.set_active(net.wifi_enabled);
    st.borrow_mut().ignore_wifi_switch = false;

    if let Some(err) = wifi_err {
        w.wifi_error_box.set_text(&err);
        w.wifi_error_box.set_visible(true);
    } else {
        w.wifi_error_box.set_visible(false);
    }

    // Hide password prompt when Wi-Fi is not usable
    if !net.has_wifi_adapter || !net.wifi_hw_enabled || !net.wifi_enabled {
        w.wifi_pw_box.set_visible(false);
        st.borrow_mut().password_prompt_ssid = None;
    }

    clear_box(&w.wifi_list_box);
    if !net.has_wifi_adapter {
        w.wifi_empty_label.set_text("No Wi-Fi adapter detected");
        w.wifi_empty_label.set_visible(true);
    } else if !net.wifi_hw_enabled {
        w.wifi_empty_label
            .set_text("Wi-Fi is disabled by hardware switch");
        w.wifi_empty_label.set_visible(true);
    } else if !net.wifi_enabled {
        w.wifi_empty_label.set_text("Wi-Fi is turned off");
        w.wifi_empty_label.set_visible(true);
    } else if net.networks.is_empty() {
        w.wifi_empty_label
            .set_text("No Wi-Fi networks found. Click refresh to scan.");
        w.wifi_empty_label.set_visible(true);
    } else {
        w.wifi_empty_label.set_visible(false);
        for item in &net.networks {
            let b = Button::new();
            b.add_css_class(if item.active {
                "net-row-active"
            } else {
                "net-row"
            });

            let row = GtkBox::new(Orientation::Horizontal, 8);
            let icon_name = if item.signal >= 75 {
                "network-wireless-signal-excellent-symbolic"
            } else if item.signal >= 50 {
                "network-wireless-signal-good-symbolic"
            } else if item.signal >= 25 {
                "network-wireless-signal-ok-symbolic"
            } else {
                "network-wireless-signal-weak-symbolic"
            };
            let ic = Image::from_icon_name(icon_name);
            ic.set_pixel_size(15);
            ic.set_valign(Align::Center);

            let col = GtkBox::new(Orientation::Vertical, 1);
            col.set_hexpand(true);
            let name_lbl = Label::new(Some(&item.ssid));
            name_lbl.add_css_class("pill-label");
            name_lbl.set_halign(Align::Start);
            name_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

            let sub_text = if item.active {
                "Connected — Click to disconnect".to_string()
            } else {
                let mut parts = Vec::new();
                if item.saved {
                    parts.push("Saved");
                }
                if item.is_secured() {
                    parts.push(item.security.as_str());
                } else {
                    parts.push("Open");
                }
                parts.join(" · ")
            };
            let sub_lbl = Label::new(Some(&sub_text));
            sub_lbl.add_css_class("pop-small");
            sub_lbl.set_halign(Align::Start);
            sub_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

            col.append(&name_lbl);
            col.append(&sub_lbl);

            let sig_lbl = Label::new(Some(&format!("{}%", item.signal)));
            sig_lbl.add_css_class("pop-small");

            row.append(&ic);
            row.append(&col);
            if item.is_secured() && !item.active {
                let lock = Image::from_icon_name("changes-prevent-symbolic");
                lock.set_pixel_size(12);
                lock.set_valign(Align::Center);
                row.append(&lock);
            }
            row.append(&sig_lbl);
            b.set_child(Some(&row));

            let ssid = item.ssid.clone();
            let active = item.active;
            let saved = item.saved;
            let secured = item.is_secured();
            let tx_c = tx.clone();
            let st_c = st.clone();
            let pw_box = w.wifi_pw_box.clone();
            let pw_title = w.wifi_pw_title.clone();
            let pw_entry = w.wifi_pw_entry.clone();

            b.connect_clicked(move |_| {
                st_c.borrow_mut().wifi_error = None;
                if active {
                    let s2 = ssid.clone();
                    let tx2 = tx_c.clone();
                    thread::spawn(move || {
                        let res = connectivity::disconnect_wifi(&s2);
                        let _ = tx2.send(UiEvent::WifiActionResult(res));
                        let _ = tx2.send(UiEvent::Snapshot(ConnectivitySnapshot::collect()));
                    });
                } else if saved || !secured {
                    let s2 = ssid.clone();
                    let tx2 = tx_c.clone();
                    thread::spawn(move || {
                        let res = connectivity::connect_wifi(&s2, None, saved);
                        let _ = tx2.send(UiEvent::WifiActionResult(res));
                        let _ = tx2.send(UiEvent::Snapshot(ConnectivitySnapshot::collect()));
                    });
                } else {
                    st_c.borrow_mut().password_prompt_ssid = Some(ssid.clone());
                    pw_title.set_text(&format!("Password for {ssid}"));
                    pw_entry.set_text("");
                    pw_box.set_visible(true);
                    pw_entry.grab_focus();
                }
            });

            w.wifi_list_box.append(&b);
        }
    }

    // --- Bluetooth button & popover ---
    let connected_devs: Vec<_> = bt.devices.iter().filter(|d| d.connected).collect();
    let bt_dot_cls = if !bt.has_adapter {
        "dot-red"
    } else if !connected_devs.is_empty() {
        "dot-green"
    } else if bt.powered && !bt.blocked {
        "dot-blue"
    } else {
        "dot-amber"
    };
    set_dot_class(&w.bt_dot, bt_dot_cls);
    set_dot_class(&w.bt_summary_dot, bt_dot_cls);

    w.bt_icon.set_icon_name(Some(if !bt.has_adapter || !bt.powered || bt.blocked {
        "bluetooth-disabled-symbolic"
    } else {
        "bluetooth-active-symbolic"
    }));

    let bt_txt = if !bt.has_adapter {
        "No BT".to_string()
    } else if bt.blocked {
        "BT Blocked".to_string()
    } else if !bt.powered {
        "BT Off".to_string()
    } else if connected_devs.len() == 1 {
        connected_devs[0].name.clone()
    } else if connected_devs.len() > 1 {
        format!("{} BT", connected_devs.len())
    } else {
        "BT On".to_string()
    };
    w.bt_label.set_text(&bt_txt);

    let bt_tip = if !bt.has_adapter {
        "Bluetooth: No adapter detected".to_string()
    } else if bt.blocked {
        "Bluetooth: Blocked by rfkill".to_string()
    } else if !bt.powered {
        "Bluetooth: Turned off".to_string()
    } else if !connected_devs.is_empty() {
        let names = connected_devs
            .iter()
            .map(|d| d.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        format!("Bluetooth: {names}")
    } else {
        format!("Bluetooth ({}) · Ready", bt.adapter_name)
    };
    w.bt_btn.set_tooltip_text(Some(&bt_tip));
    let bt_scanning = st.borrow().bt_scanning;
    w.bt_scan_btn
        .set_sensitive(bt.has_adapter && bt.powered && !bt.blocked && !bt_scanning);

    let bt_badge_txt = if !bt.has_adapter {
        "No Adapter".to_string()
    } else if bt.blocked {
        "Blocked".to_string()
    } else if !bt.powered {
        "Off".to_string()
    } else if !connected_devs.is_empty() {
        format!("{} Connected", connected_devs.len())
    } else {
        "On".to_string()
    };
    w.bt_badge.set_text(&bt_badge_txt);

    let bt_sum_txt = if !bt.has_adapter {
        "No Bluetooth controller found".to_string()
    } else {
        let name = if bt.adapter_name.is_empty() {
            "Bluetooth Adapter"
        } else {
            &bt.adapter_name
        };
        if bt.blocked {
            format!("{name} (Blocked)")
        } else if !bt.powered {
            format!("{name} (Off)")
        } else if !connected_devs.is_empty() {
            format!("{name} · {} active", connected_devs.len())
        } else {
            format!("{name} · Ready")
        }
    };
    w.bt_summary_label.set_text(&bt_sum_txt);

    st.borrow_mut().ignore_bt_switch = true;
    w.bt_switch.set_sensitive(bt.has_adapter);
    w.bt_switch.set_active(bt.powered && !bt.blocked);
    st.borrow_mut().ignore_bt_switch = false;

    if let Some(err) = bt_err {
        w.bt_error_box.set_text(&err);
        w.bt_error_box.set_visible(true);
    } else {
        w.bt_error_box.set_visible(false);
    }

    clear_box(&w.bt_list_box);
    if !bt.has_adapter {
        w.bt_empty_label.set_text("No Bluetooth adapter detected");
        w.bt_empty_label.set_visible(true);
    } else if bt.blocked {
        w.bt_empty_label
            .set_text("Bluetooth is blocked by rfkill. Toggle on to unblock.");
        w.bt_empty_label.set_visible(true);
    } else if !bt.powered {
        w.bt_empty_label.set_text("Bluetooth is turned off");
        w.bt_empty_label.set_visible(true);
    } else if bt.devices.is_empty() {
        w.bt_empty_label
            .set_text("No Bluetooth devices found. Click refresh to scan.");
        w.bt_empty_label.set_visible(true);
    } else {
        w.bt_empty_label.set_visible(false);
        for dev in &bt.devices {
            let b = Button::new();
            b.add_css_class(if dev.connected {
                "net-row-active"
            } else {
                "net-row"
            });

            let row = GtkBox::new(Orientation::Horizontal, 8);
            let ic = Image::from_icon_name(if dev.connected {
                "bluetooth-active-symbolic"
            } else {
                "bluetooth-symbolic"
            });
            ic.set_pixel_size(15);
            ic.set_valign(Align::Center);

            let col = GtkBox::new(Orientation::Vertical, 1);
            col.set_hexpand(true);
            let name_lbl = Label::new(Some(&dev.name));
            name_lbl.add_css_class("pill-label");
            name_lbl.set_halign(Align::Start);
            name_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

            let sub = if dev.connected {
                "Connected — Click to disconnect"
            } else if dev.paired {
                "Paired — Click to connect"
            } else {
                dev.address.as_str()
            };
            let sub_lbl = Label::new(Some(sub));
            sub_lbl.add_css_class("pop-small");
            sub_lbl.set_halign(Align::Start);
            sub_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

            col.append(&name_lbl);
            col.append(&sub_lbl);
            row.append(&ic);
            row.append(&col);

            if let Some(pct) = dev.battery {
                let bat = Label::new(Some(&format!("{pct}%")));
                bat.add_css_class("pop-small");
                row.append(&bat);
            }

            b.set_child(Some(&row));

            let addr = dev.address.clone();
            let connected = dev.connected;
            let paired = dev.paired;
            let tx_c = tx.clone();
            let st_c = st.clone();
            b.connect_clicked(move |_| {
                st_c.borrow_mut().bt_error = None;
                let a2 = addr.clone();
                let tx2 = tx_c.clone();
                thread::spawn(move || {
                    let res = if connected {
                        connectivity::bt_disconnect(&a2)
                    } else if paired {
                        connectivity::bt_connect(&a2)
                    } else {
                        connectivity::bt_pair_and_connect(&a2)
                    };
                    let _ = tx2.send(UiEvent::BtActionResult(res));
                    let _ = tx2.send(UiEvent::Snapshot(ConnectivitySnapshot::collect()));
                });
            });

            w.bt_list_box.append(&b);
        }
    }
}
