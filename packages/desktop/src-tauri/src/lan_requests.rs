//! The native process owns approvals even when the management WebView is
//! hidden or suspended. Never present two requests on top of one another.
use crate::{preferences, runtime::QuitState};
use ossia_backend::{UiLanguage, UiTheme, ipc, server};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::oneshot;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[derive(Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    name: String,
    expires_at: u64,
    #[serde(flatten)]
    kind: Kind,
}

#[derive(Deserialize, Clone, PartialEq, Eq)]
#[serde(untagged)]
enum Kind {
    Pair { code: String },
    Copy { title: String, address: String },
}

#[derive(Deserialize)]
struct Snapshot {
    enabled: bool,
    #[serde(default)]
    pending: Vec<Request>,
    #[serde(default)]
    copies: Vec<Request>,
}

impl Snapshot {
    fn live(&self, time: u64) -> impl Iterator<Item = &Request> {
        self.pending
            .iter()
            .chain(&self.copies)
            .filter(move |r| self.enabled && r.expires_at > time)
    }
}

struct Prompt {
    title: &'static str,
    body: String,
    allow: &'static str,
    deny: &'static str,
    #[cfg(target_os = "macos")]
    theme: UiTheme,
}

// Keep untrusted names on one line and separate from the approval instructions.
fn label(raw: &str) -> String {
    let mut text = raw.chars().filter(|c| {
        !c.is_control() && !matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
    });
    let mut result: String = text.by_ref().take(120).collect();
    if text.next().is_some() {
        result.push('…');
    }
    result
}

impl Request {
    fn decision(&self, allow: bool) -> Value {
        let action = match (&self.kind, allow) {
            (Kind::Pair { .. }, true) => "approve",
            (Kind::Pair { .. }, false) => "deny",
            (Kind::Copy { .. }, true) => "approveCopy",
            (Kind::Copy { .. }, false) => "denyCopy",
        };
        json!({"action":action,"value":self.id})
    }

    fn prompt(&self, language: UiLanguage, _theme: UiTheme) -> Prompt {
        let zh = language == UiLanguage::ZhCn;
        let name = label(&self.name);
        let (title, body, allow) = match &self.kind {
            Kind::Pair { code } => {
                let code = if code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()) {
                    format!("{} {}", &code[..3], &code[3..])
                } else {
                    label(code)
                };
                if zh {
                    (
                        "允许连接乐谱库？",
                        format!(
                            "{name}  ·  {code}\n\n请确认两台设备上的数字相同。允许后，此设备可以浏览、下载、导出和播放乐谱，并同步标注与绘画。"
                        ),
                        "允许连接",
                    )
                } else {
                    (
                        "Allow library access?",
                        format!(
                            "{name}  ·  {code}\n\nCheck that both devices show the same code. This device can browse, download, export and play scores, and sync annotations and drawings."
                        ),
                        "Allow",
                    )
                }
            }
            Kind::Copy { title, address } => {
                let score = label(title);
                if zh {
                    (
                        "允许复制这份乐谱？",
                        format!(
                            "{name}\n{address}\n\n《{score}》\n\n副本包含源文件和历史版本。对方可以独立编辑副本，不会改动你的原谱。"
                        ),
                        "允许本次复制",
                    )
                } else {
                    (
                        "Allow this device to copy the score?",
                        format!(
                            "{name}\n{address}\n\n“{score}”\n\nThe copy includes source files and version history. The recipient can edit it independently without changing your original score."
                        ),
                        "Allow once",
                    )
                }
            }
        };
        Prompt {
            title,
            body,
            allow,
            deny: if zh { "拒绝" } else { "Deny" },
            #[cfg(target_os = "macos")]
            theme: _theme,
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

struct Active {
    instance: String,
    request: Request,
    cancelled: Arc<AtomicBool>,
    answer: oneshot::Receiver<bool>,
}

impl Active {
    fn valid(&self, instance: &str, snapshot: &Snapshot, time: u64) -> bool {
        self.instance == instance
            && !self.cancelled.load(Ordering::Acquire)
            && snapshot.live(time).any(|r| *r == self.request)
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

fn present(
    app: &tauri::AppHandle,
    prompt: Prompt,
    cancelled: Arc<AtomicBool>,
) -> oneshot::Receiver<bool> {
    let (send, answer) = oneshot::channel();
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(move || {
        let _ = send.send(macos::show(prompt, cancelled));
    });
    #[cfg(windows)]
    tauri::async_runtime::spawn_blocking(move || {
        let _ = send.send(windows::show(prompt, cancelled));
    });
    #[cfg(not(any(target_os = "macos", windows)))]
    tauri::async_runtime::spawn(async move {
        let outcome = rfd::AsyncMessageDialog::new()
            .set_title(prompt.title)
            .set_description(prompt.body)
            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                prompt.deny.into(),
                prompt.allow.into(),
            ))
            .show()
            .await;
        let allow = !cancelled.load(Ordering::Acquire)
            && outcome == rfd::MessageDialogResult::Custom(prompt.allow.into());
        let _ = send.send(allow);
    });
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    answer
}

async fn pending(config: &server::Config) -> Option<(String, String, Snapshot)> {
    let discovery = ipc::connect(&config.home).await.ok()?;
    let data = ipc::call(&discovery.endpoint, "management-lan", Value::Null)
        .await
        .ok()?;
    Some((
        discovery.runtime.instance_id,
        discovery.endpoint,
        serde_json::from_value(data).ok()?,
    ))
}

pub(crate) fn watch(app: tauri::AppHandle, config: server::Config, quit: Arc<QuitState>) {
    tauri::async_runtime::spawn(async move {
        let mut current: Option<Active> = None;
        loop {
            tokio::time::sleep(Duration::from_millis(800)).await;
            if quit.stopping() {
                current = None;
                continue;
            }
            let Ok(Some((instance, endpoint, snapshot))) =
                tokio::time::timeout(Duration::from_secs(3), pending(&config)).await
            else {
                // Keep the slot until the native window acknowledges dismissal.
                if let Some(active) = &mut current {
                    active.cancelled.store(true, Ordering::Release);
                    if active.answer.try_recv() != Err(oneshot::error::TryRecvError::Empty) {
                        current = None;
                    }
                }
                continue;
            };
            if !snapshot.enabled && current.is_none() {
                tokio::time::sleep(Duration::from_secs(3)).await;
                continue;
            }
            if let Some(active) = &mut current {
                if !active.valid(&instance, &snapshot, now()) {
                    active.cancelled.store(true, Ordering::Release);
                }
                match active.answer.try_recv() {
                    Err(oneshot::error::TryRecvError::Empty) => continue,
                    Ok(allow) if active.valid(&instance, &snapshot, now()) && !quit.stopping() => {
                        let _ =
                            ipc::call(&endpoint, "management-lan", active.request.decision(allow))
                                .await;
                    }
                    _ => {}
                }
                current = None;
                continue;
            }
            let Some(next) = snapshot.live(now()).min_by_key(|r| r.expires_at) else {
                continue;
            };
            let Ok(prefs) = ossia_backend::preferences::load(&config.home) else {
                continue;
            };
            let cancelled = Arc::new(AtomicBool::new(false));
            let answer = present(
                &app,
                next.prompt(preferences::language(&prefs), prefs.theme),
                cancelled.clone(),
            );
            current = Some(Active {
                instance,
                request: next.clone(),
                cancelled,
                answer,
            });
        }
    });
}

#[cfg(test)]
#[path = "../tests/lan_requests.rs"]
mod tests;
