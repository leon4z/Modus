// Purpose: Apply the interface scale and remember where the main window was left.

use tauri::{AppHandle, LogicalSize, Manager, WebviewWindow};

use crate::domains::settings::{get_ui_scale, set_ui_scale_domain};

fn scale_factor(scale: &str) -> Option<f64> {
    match scale {
        "small" => Some(0.9),
        "standard" => Some(1.0),
        "large" => Some(1.1),
        "xlarge" => Some(1.25),
        _ => None,
    }
}

/// Zooming shrinks the page's own viewport, so the window limits grow with it to keep the layout at
/// its designed width. A small screen wins over that width.
fn apply_scale(window: &WebviewWindow, factor: f64) -> tauri::Result<()> {
    window.set_zoom(factor)?;
    let config = window.app_handle().config();
    let Some(base) = config.app.windows.first() else {
        return Ok(());
    };
    let work_area = window
        .current_monitor()?
        .map(|monitor| monitor.work_area().size.to_logical::<f64>(monitor.scale_factor()));
    let (screen_width, screen_height) = work_area
        .map_or((f64::INFINITY, f64::INFINITY), |size| (size.width, size.height));
    let min = LogicalSize::new(
        (base.min_width.unwrap_or(base.width) * factor).min(screen_width),
        (base.min_height.unwrap_or(base.height) * factor).min(screen_height),
    );
    window.set_min_size(Some(min))?;
    if let (Some(width), Some(height)) = (base.max_width, base.max_height) {
        let growth = factor.max(1.0);
        window.set_max_size(Some(LogicalSize::new(width * growth, height * growth)))?;
    }
    if window.is_fullscreen()? {
        return Ok(());
    }
    let current = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);
    if current.width < min.width || current.height < min.height {
        window.set_size(LogicalSize::new(
            current.width.max(min.width),
            current.height.max(min.height),
        ))?;
    }
    Ok(())
}

/// A cosmetic failure must never stop the app from starting.
pub(super) fn restore(window: &WebviewWindow) {
    #[cfg(target_os = "macos")]
    remember_frame(window);
    let factor = scale_factor(&get_ui_scale()).unwrap_or(1.0);
    if let Err(err) = apply_scale(window, factor) {
        eprintln!("interface scale unavailable: {err}");
    }
}

/// AppKit stores the frame on every move, skips full screen, and brings the window back onto a
/// visible display when the old one is gone.
#[cfg(target_os = "macos")]
fn remember_frame(window: &WebviewWindow) {
    let Some(ns_window) = super::runtime::native_window(window) else {
        return;
    };
    ns_window.setFrameAutosaveName(&objc2_foundation::NSString::from_str("main"));
}

#[tauri::command]
pub fn set_ui_scale(app: AppHandle, scale: String) -> Result<(), String> {
    let factor = scale_factor(&scale).ok_or("unsupported interface scale")?;
    set_ui_scale_domain(scale)?;
    let window = app.get_webview_window("main").ok_or("window_unavailable")?;
    apply_scale(&window, factor).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::scale_factor;

    #[test]
    fn only_known_scales_are_accepted() {
        assert_eq!(scale_factor("standard"), Some(1.0));
        assert_eq!(scale_factor("xlarge"), Some(1.25));
        assert_eq!(scale_factor("2.0"), None);
    }
}
