// Purpose: The native sheet owns cancellation. A late reply must never complete a newer translation.
#[cfg(not(target_os = "macos"))]
pub(super) async fn translate(_: &[&str], _: &str) -> Result<Vec<String>, String> {
    Err("system_unsupported".into())
}

#[cfg(target_os = "macos")]
pub(super) async fn translate(parts: &[&str], target: &str) -> Result<Vec<String>, String> {
    use std::ffi::{c_char, CStr, CString};
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    };
    use tokio::sync::oneshot;

    static NEXT: AtomicU64 = AtomicU64::new(1);
    static PENDING: Mutex<Option<(u64, oneshot::Sender<String>)>> = Mutex::new(None);
    extern "C" {
        fn modus_system_translate(
            id: u64,
            json: *const c_char,
            into_chinese: bool,
            reply: extern "C" fn(u64, *const c_char),
        );
    }
    extern "C" fn reply(id: u64, result: *const c_char) {
        let Ok(mut pending) = PENDING.lock() else {
            return;
        };
        if pending.as_ref().is_some_and(|(active, _)| *active == id) {
            if let Some((_, sender)) = pending.take() {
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
        }
    }

    let json = CString::new(serde_json::to_vec(parts).map_err(|_| "system_failed")?)
        .map_err(|_| "system_failed")?;
    let (tx, rx) = oneshot::channel();
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    {
        let mut pending = PENDING.lock().map_err(|_| "system_failed")?;
        if pending
            .as_ref()
            .is_some_and(|(_, sender)| !sender.is_closed())
        {
            return Err("system_busy".into());
        }
        *pending = Some((id, tx));
    }
    // The bridge copies the input synchronously and schedules UI work on the main thread.
    unsafe { modus_system_translate(id, json.as_ptr(), target == "zh-CN", reply) };
    let value = rx.await.map_err(|_| "system_failed")?;
    match value.as_str() {
        "system_unsupported" | "system_busy" | "system_cancelled" => Err(value),
        _ => serde_json::from_str(&value).map_err(|_| "system_failed".into()),
    }
}
