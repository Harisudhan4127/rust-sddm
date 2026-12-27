pub const CSS: &str = r#"
window {
    background-color: #0b0d12;
    color: #ffffff;
    font-family: "RedHatDisplay", "Noto Sans", sans-serif;
}

.scrim {
    background: linear-gradient(
        180deg,
        rgba(7, 9, 14, 0.58) 0%,
        rgba(7, 9, 14, 0.28) 45%,
        rgba(7, 9, 14, 0.66) 100%
    );
}

.login-scrim {
    background-color: rgba(6, 8, 12, 0.48);
}

.glass-pill {
    background-color: rgba(12, 15, 22, 0.72);
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 10px;
    padding: 7px 13px;
    color: #ffffff;
    transition: background-color 140ms ease, border-color 140ms ease;
}

button.glass-pill,
menubutton.glass-pill > button {
    box-shadow: none;
    background-image: none;
    background-color: transparent;
    border: none;
    padding: 0;
    min-height: 0;
    min-width: 0;
    color: #ffffff;
}

menubutton.glass-pill {
    padding: 0;
    background-color: rgba(12, 15, 22, 0.72);
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 10px;
}

menubutton.glass-pill > button {
    padding: 7px 13px;
    border-radius: 9px;
}

menubutton.glass-pill:hover,
menubutton.glass-pill > button:checked,
menubutton.glass-pill:focus-within {
    background-color: rgba(24, 30, 42, 0.88);
    border-color: rgba(255, 255, 255, 0.34);
}

.sys-title {
    font-size: 13px;
    font-weight: 700;
    color: #ffffff;
}

.sys-subtitle {
    font-size: 10px;
    font-weight: 500;
    color: rgba(255, 255, 255, 0.78);
}

.status-dot {
    min-width: 8px;
    min-height: 8px;
    border-radius: 99px;
    border: 1px solid rgba(0, 0, 0, 0.65);
}

.dot-green {
    background-color: #5ce08a;
}

.dot-amber {
    background-color: #f2c94c;
}

.dot-blue {
    background-color: #8ab4f8;
}

.dot-red {
    background-color: #e06c75;
}

.pill-label {
    font-size: 11px;
    font-weight: 600;
    color: #ffffff;
}

.lock-clock {
    font-size: 86px;
    font-weight: 900;
    letter-spacing: -2px;
    color: #ffffff;
    text-shadow: 0 6px 28px rgba(0, 0, 0, 0.55);
}

.lock-date {
    font-size: 16px;
    font-weight: 600;
    color: rgba(255, 255, 255, 0.92);
    text-shadow: 0 2px 12px rgba(0, 0, 0, 0.55);
}

.lock-hint {
    font-size: 12px;
    font-weight: 500;
    color: rgba(255, 255, 255, 0.82);
    letter-spacing: 0.4px;
}

.hint-pill {
    background-color: rgba(12, 15, 22, 0.46);
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 999px;
    padding: 7px 16px;
}

.avatar-frame {
    border-radius: 999px;
    border: 2px solid rgba(255, 255, 255, 0.68);
    background-color: rgba(15, 18, 26, 0.8);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.5);
    padding: 0;
}

.avatar-pic {
    border-radius: 999px;
}

.avatar-initials {
    font-size: 32px;
    font-weight: 800;
    color: #ffffff;
}

.user-name {
    font-size: 22px;
    font-weight: 800;
    color: #ffffff;
    text-shadow: 0 2px 10px rgba(0, 0, 0, 0.5);
}

.user-handle {
    font-size: 12px;
    font-weight: 500;
    color: rgba(255, 255, 255, 0.72);
}

entry.password-input {
    background-color: rgba(12, 15, 22, 0.76);
    background-image: none;
    border: 1px solid rgba(255, 255, 255, 0.24);
    border-radius: 10px;
    color: #ffffff;
    padding: 0 12px;
    min-width: 260px;
    min-height: 40px;
    font-size: 13px;
    box-shadow: none;
}

entry.password-input > text {
    color: #ffffff;
    caret-color: #5ce08a;
}

entry.password-input > text > placeholder {
    color: rgba(255, 255, 255, 0.52);
}

entry.password-input:focus-within {
    border-color: #5ce08a;
    background-color: rgba(12, 15, 22, 0.9);
}

button.login-btn {
    background-color: rgba(255, 255, 255, 0.18);
    background-image: none;
    border: 1px solid rgba(255, 255, 255, 0.28);
    border-radius: 10px;
    min-width: 42px;
    min-height: 40px;
    color: #ffffff;
    box-shadow: none;
}

button.login-btn:hover {
    background-color: #5ce08a;
    border-color: #5ce08a;
    color: #0b120e;
}

.auth-msg-error {
    color: #ff99a1;
    background-color: rgba(224, 108, 117, 0.22);
    border: 1px solid rgba(224, 108, 117, 0.42);
    border-radius: 8px;
    padding: 6px 12px;
    font-size: 12px;
    font-weight: 600;
}

.auth-msg-ok {
    color: #7eeea3;
    background-color: rgba(92, 224, 138, 0.16);
    border: 1px solid rgba(92, 224, 138, 0.36);
    border-radius: 8px;
    padding: 6px 12px;
    font-size: 12px;
    font-weight: 600;
}

.caps-warn {
    color: #f2c94c;
    font-size: 11px;
    font-weight: 600;
}

popover > contents {
    background-color: rgba(13, 16, 23, 0.95);
    border: 1px solid rgba(255, 255, 255, 0.18);
    border-radius: 12px;
    padding: 14px;
    color: #ffffff;
    box-shadow: 0 14px 40px rgba(0, 0, 0, 0.65);
}

popover arrow {
    background-color: rgba(13, 16, 23, 0.95);
    border: 1px solid rgba(255, 255, 255, 0.18);
}

.pop-title {
    font-size: 13px;
    font-weight: 700;
    color: #ffffff;
}

.pop-badge {
    font-size: 9px;
    font-weight: 700;
    color: #ffffff;
    background-color: rgba(255, 255, 255, 0.15);
    border-radius: 5px;
    padding: 2px 7px;
}

.pop-card {
    background-color: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 8px;
    padding: 8px 10px;
}

.pop-sep {
    background-color: rgba(255, 255, 255, 0.1);
    min-height: 1px;
}

.pop-error {
    background-color: rgba(224, 108, 117, 0.24);
    border: 1px solid rgba(224, 108, 117, 0.45);
    border-radius: 7px;
    padding: 6px 10px;
    font-size: 11px;
    color: #ffd5d8;
}

.pop-muted {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.7);
    padding: 8px 4px;
}

.pop-small {
    font-size: 10px;
    color: rgba(255, 255, 255, 0.68);
}

button.pop-icon-btn {
    background: transparent;
    background-image: none;
    border: none;
    border-radius: 6px;
    min-width: 26px;
    min-height: 26px;
    padding: 4px;
    color: #ffffff;
    box-shadow: none;
}

button.pop-icon-btn:hover {
    background-color: rgba(255, 255, 255, 0.16);
}

button.pop-icon-btn:disabled {
    opacity: 0.35;
}

button.net-row {
    background: transparent;
    background-image: none;
    border: 1px solid transparent;
    border-radius: 8px;
    padding: 7px 9px;
    color: #ffffff;
    box-shadow: none;
}

button.net-row:hover {
    background-color: rgba(255, 255, 255, 0.12);
    border-color: rgba(255, 255, 255, 0.1);
}

button.net-row-active {
    background-color: rgba(92, 224, 138, 0.18);
    background-image: none;
    border: 1px solid rgba(92, 224, 138, 0.4);
    border-radius: 8px;
    padding: 7px 9px;
    color: #ffffff;
    box-shadow: none;
}

button.net-row-active:hover {
    background-color: rgba(92, 224, 138, 0.25);
}

button.accent-btn {
    background-color: #5ce08a;
    background-image: none;
    border: none;
    border-radius: 6px;
    color: #0b120e;
    font-size: 11px;
    font-weight: 700;
    padding: 5px 14px;
    box-shadow: none;
}

button.accent-btn:hover {
    background-color: #72e89c;
}

button.ghost-btn {
    background-color: transparent;
    background-image: none;
    border: 1px solid rgba(255, 255, 255, 0.18);
    border-radius: 6px;
    color: #ffffff;
    font-size: 11px;
    font-weight: 600;
    padding: 5px 14px;
    box-shadow: none;
}

button.ghost-btn:hover {
    background-color: rgba(255, 255, 255, 0.12);
}

/* Explicit min dimensions prevent GTK4 Gizmo negative min-size warnings */
switch {
    background-color: rgba(255, 255, 255, 0.24);
    border: none;
    border-radius: 99px;
    min-width: 44px;
    min-height: 24px;
    padding: 2px;
    margin: 0;
    color: transparent;
    font-size: 0;
}

switch:checked {
    background-color: #5ce08a;
}

switch:disabled {
    opacity: 0.35;
}

switch > slider {
    background-color: #ffffff;
    border: none;
    border-radius: 99px;
    min-width: 18px;
    min-height: 18px;
    margin: 0;
    padding: 0;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.4);
}

entry.wifi-pw-input {
    background-color: rgba(0, 0, 0, 0.42);
    background-image: none;
    border: 1px solid rgba(255, 255, 255, 0.22);
    border-radius: 6px;
    color: #ffffff;
    padding: 0 10px;
    min-height: 32px;
    font-size: 11px;
    box-shadow: none;
}

entry.wifi-pw-input:focus-within {
    border-color: #5ce08a;
}

dropdown > button {
    background-color: rgba(12, 15, 22, 0.72);
    background-image: none;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 10px;
    color: #ffffff;
    padding: 6px 13px;
    font-size: 11px;
    font-weight: 600;
    box-shadow: none;
}

dropdown > button:hover {
    background-color: rgba(24, 30, 42, 0.88);
    border-color: rgba(255, 255, 255, 0.34);
}

dropdown popover > contents {
    padding: 6px;
}

dropdown popover listview row {
    border-radius: 6px;
    padding: 6px 10px;
}

dropdown popover listview row:hover,
dropdown popover listview row:selected {
    background-color: rgba(92, 224, 138, 0.22);
}

tooltip {
    background-color: rgba(13, 16, 23, 0.94);
    border: 1px solid rgba(255, 255, 255, 0.18);
    border-radius: 8px;
    color: #ffffff;
}

tooltip > box {
    padding: 4px 8px;
}
"#;
