use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::env;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;

/// greetd IPC protocol client (length-prefixed JSON over GREETD_SOCK).
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Request {
    CreateSession {
        username: String,
    },
    PostAuthMessageResponse {
        response: Option<String>,
    },
    StartSession {
        cmd: Vec<String>,
        env: Vec<String>,
    },
    CancelSession,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(dead_code)]
enum Response {
    Success,
    Error {
        error_type: String,
        description: String,
    },
    AuthMessage {
        auth_message_type: String,
        auth_message: String,
    },
}

pub enum AuthOutcome {
    Authenticated,
    Failed(String),
    PreviewSuccess(String),
}

pub fn has_greetd_socket() -> bool {
    env::var("GREETD_SOCK")
        .map(|s| !s.is_empty())
        .unwrap_or(false)
}

fn send_request(stream: &mut UnixStream, req: &Request) -> Result<Response> {
    let payload = serde_json::to_vec(req).context("serialize greetd request")?;
    let len = (payload.len() as u32).to_ne_bytes();
    stream.write_all(&len).context("write request length")?;
    stream.write_all(&payload).context("write request body")?;
    stream.flush().context("flush greetd socket")?;

    let mut len_buf = [0u8; 4];
    stream
        .read_exact(&mut len_buf)
        .context("read response length")?;
    let resp_len = u32::from_ne_bytes(len_buf) as usize;
    if resp_len > 1024 * 1024 {
        return Err(anyhow!("greetd response too large ({resp_len} bytes)"));
    }
    let mut body = vec![0u8; resp_len];
    stream
        .read_exact(&mut body)
        .context("read response body")?;
    serde_json::from_slice(&body).context("deserialize greetd response")
}

fn split_cmd(exec: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    for ch in exec.chars() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            c if c.is_whitespace() && !in_single && !in_double => {
                if !current.is_empty() {
                    parts.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

pub fn authenticate_and_start(username: &str, password: &str, session_exec: &str) -> AuthOutcome {
    let Ok(sock_path) = env::var("GREETD_SOCK") else {
        return AuthOutcome::PreviewSuccess(format!(
            "Preview mode: would start \"{session_exec}\" as {username} (set GREETD_SOCK under greetd for real login)."
        ));
    };
    if sock_path.is_empty() {
        return AuthOutcome::PreviewSuccess(format!(
            "Preview mode: would start \"{session_exec}\" as {username}."
        ));
    }

    let mut stream = match UnixStream::connect(&sock_path) {
        Ok(s) => s,
        Err(e) => return AuthOutcome::Failed(format!("Cannot connect to greetd: {e}")),
    };

    let mut resp = match send_request(
        &mut stream,
        &Request::CreateSession {
            username: username.to_string(),
        },
    ) {
        Ok(r) => r,
        Err(e) => return AuthOutcome::Failed(format!("Session error: {e}")),
    };

    loop {
        match resp {
            Response::Success => {
                let cmd = split_cmd(session_exec);
                match send_request(
                    &mut stream,
                    &Request::StartSession {
                        cmd,
                        env: Vec::new(),
                    },
                ) {
                    Ok(Response::Success) => return AuthOutcome::Authenticated,
                    Ok(Response::Error { description, .. }) => {
                        let _ = send_request(&mut stream, &Request::CancelSession);
                        return AuthOutcome::Failed(description);
                    }
                    Ok(_) => {
                        let _ = send_request(&mut stream, &Request::CancelSession);
                        return AuthOutcome::Failed("Unexpected greetd start response".to_string());
                    }
                    Err(e) => {
                        let _ = send_request(&mut stream, &Request::CancelSession);
                        return AuthOutcome::Failed(format!("Failed to start session: {e}"));
                    }
                }
            }
            Response::AuthMessage {
                auth_message_type,
                auth_message,
            } => {
                let reply = match auth_message_type.as_str() {
                    "secret" | "visible" => Some(password.to_string()),
                    "info" | "error" => None,
                    _ => {
                        let _ = send_request(&mut stream, &Request::CancelSession);
                        return AuthOutcome::Failed(format!("Unsupported auth prompt: {auth_message}"));
                    }
                };
                resp = match send_request(
                    &mut stream,
                    &Request::PostAuthMessageResponse { response: reply },
                ) {
                    Ok(r) => r,
                    Err(e) => {
                        let _ = send_request(&mut stream, &Request::CancelSession);
                        return AuthOutcome::Failed(format!("Auth error: {e}"));
                    }
                };
            }
            Response::Error { description, .. } => {
                let _ = send_request(&mut stream, &Request::CancelSession);
                return AuthOutcome::Failed(description);
            }
        }
    }
}
