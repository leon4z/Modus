// Purpose: Keep language checks independent of the one native translation sheet.
use tauri::ipc::Channel;

#[cfg(not(target_os = "macos"))]
pub(super) async fn status() -> Result<&'static str, String> {
    Ok("unsupported")
}

#[cfg(not(target_os = "macos"))]
pub(super) async fn translate(
    _: &[&str],
    _: &str,
    _: Option<Channel<&'static str>>,
) -> Result<Vec<String>, String> {
    Err("system_unsupported".into())
}

#[cfg(target_os = "macos")]
pub(super) use native::{status, translate};

#[cfg(target_os = "macos")]
mod native {
    use super::Channel;
    use std::collections::BTreeMap;
    use std::ffi::{c_char, CStr, CString};
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    };
    use std::time::Duration;
    use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

    type Reply = extern "C" fn(u64, *const c_char);
    extern "C" {
        fn modus_system_translation_status(id: u64, reply: Reply);
        fn modus_system_translate(
            id: u64,
            json: *const c_char,
            into_chinese: bool,
            ui_language: *const c_char,
            reply: Reply,
        );
    }

    static NEXT: AtomicU64 = AtomicU64::new(1);
    static PENDING: Mutex<BTreeMap<u64, UnboundedSender<String>>> = Mutex::new(BTreeMap::new());

    // Removing the route on drop also covers a timed-out probe or a detached webview.
    struct Route(u64);
    impl Drop for Route {
        fn drop(&mut self) {
            if let Ok(mut pending) = PENDING.lock() {
                pending.remove(&self.0);
            }
        }
    }

    extern "C" fn reply(id: u64, result: *const c_char) {
        let Some(sender) = PENDING.lock().ok().and_then(|map| map.get(&id).cloned()) else {
            return;
        };
        // Swift owns the NUL-terminated buffer until this callback returns.
        let value = if result.is_null() {
            "system_failed".into()
        } else {
            unsafe { CStr::from_ptr(result) }
                .to_string_lossy()
                .into_owned()
        };
        let _ = sender.send(value);
    }

    async fn request(
        start: impl FnOnce(u64, Reply),
        on_stage: Option<Channel<&'static str>>,
    ) -> Result<String, String> {
        let route = Route(NEXT.fetch_add(1, Ordering::Relaxed));
        let (tx, mut rx) = unbounded_channel();
        PENDING
            .lock()
            .map_err(|_| "system_failed")?
            .insert(route.0, tx);
        start(route.0, reply);
        while let Some(value) = rx.recv().await {
            // A stage never completes the request or forwards translated content to the UI channel.
            let stage = match value.as_str() {
                "downloading" => "downloading",
                "translating" => "translating",
                _ => return Ok(value),
            };
            if let Some(channel) = &on_stage {
                let _ = channel.send(stage);
            }
        }
        Err("system_failed".into())
    }

    pub(in super::super) async fn status() -> Result<&'static str, String> {
        let probe = request(
            |id, reply| unsafe { modus_system_translation_status(id, reply) },
            None,
        );
        let value = tokio::time::timeout(Duration::from_secs(10), probe)
            .await
            .map_err(|_| "system_failed")??;
        match value.as_str() {
            "installed" => Ok("installed"),
            "download_required" => Ok("download_required"),
            "system_unsupported" => Ok("unsupported"),
            "system_unavailable" => Ok("unavailable"),
            _ => Err("system_failed".into()),
        }
    }

    pub(in super::super) async fn translate(
        parts: &[&str],
        target: &str,
        on_stage: Option<Channel<&'static str>>,
    ) -> Result<Vec<String>, String> {
        let json = CString::new(serde_json::to_vec(parts).map_err(|_| "system_failed")?)
            .map_err(|_| "system_failed")?;
        let language = crate::platform::config::load_config().language;
        let ui_language = match language.as_str() {
            "zh" => c"zh",
            "en" => c"en",
            _ => c"system",
        };
        // The bridge copies both strings synchronously before scheduling UI work.
        let value = request(
            |id, reply| unsafe {
                modus_system_translate(
                    id,
                    json.as_ptr(),
                    target == "zh-CN",
                    ui_language.as_ptr(),
                    reply,
                )
            },
            on_stage,
        )
        .await?;
        match value.as_str() {
            "system_unsupported" | "system_unavailable" | "system_busy" | "system_cancelled"
            | "system_not_ready" => Err(value),
            _ => serde_json::from_str(&value).map_err(|_| "system_failed".into()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn stages_are_not_results_and_the_channel_never_receives_sample_content() {
            let (tx, rx) = std::sync::mpsc::channel();
            let channel = Channel::new(move |message| {
                tx.send(message.deserialize::<String>().unwrap()).unwrap();
                Ok(())
            });
            let result = tauri::async_runtime::block_on(request(
                |id, deliver| {
                    deliver(id, c"downloading".as_ptr());
                    deliver(id, c"translating".as_ptr());
                    deliver(id, c"[\"sample\"]".as_ptr());
                },
                Some(channel),
            ));
            assert_eq!(result.unwrap(), "[\"sample\"]");
            assert_eq!(
                rx.try_iter().collect::<Vec<_>>(),
                ["downloading", "translating"]
            );
        }

        #[test]
        fn an_expired_probe_cannot_complete_a_later_request() {
            tauri::async_runtime::block_on(async {
                let mut old = 0;
                let probe = request(|id, _| old = id, None);
                assert!(tokio::time::timeout(Duration::from_millis(5), probe)
                    .await
                    .is_err());
                assert!(!PENDING.lock().unwrap().contains_key(&old));
                let result = request(
                    |id, deliver| {
                        deliver(old, c"installed".as_ptr());
                        deliver(id, c"system_not_ready".as_ptr());
                    },
                    None,
                )
                .await;
                assert_eq!(result.unwrap(), "system_not_ready");
            });
        }
    }
}
