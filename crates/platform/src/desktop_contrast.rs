//! Luminance probes on the visible, desktop-anchored glass. Only scalar results leave this module.
use crate::{bindings::*, desktop, live_wallpaper, window};
use pecofence_core::caption::luminance;

windows_core::link!("gdi32.dll" "system" fn GetPixel(hdc: HDC, x: i32, y: i32) -> u32);
windows_core::link!("user32.dll" "system" fn GetWindowDisplayAffinity(hwnd: HWND, affinity: *mut u32) -> windows_core::BOOL);

fn protects_content(hwnd: HWND) -> bool {
    let mut affinity = 0;
    // SAFETY: a live HWND and a caller-owned output word; unsupported windows simply fail.
    unsafe { GetWindowDisplayAffinity(hwnd, &mut affinity).as_bool() && affinity != 0 }
}

fn contains(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// Called on a worker. The caption must be on our window with Explorer's desktop directly
/// below the probe. Opaque and click-through foreign windows both disqualify the point.
pub fn visible_label_luminances(hwnd: HWND, labels: &[[i32; 4]]) -> Vec<Option<f32>> {
    let empty = || vec![None; labels.len()];
    if !desktop::is_visible(hwnd)
        || desktop::is_cloaked(hwnd)
        || desktop::window_pid(hwnd) != std::process::id()
        || protects_content(hwnd)
    {
        return empty();
    }
    let Some(host) = desktop::resolve_icon_host(desktop::detect_generation()) else {
        return empty();
    };
    let windows = desktop::top_level_windows();
    let Some(shell) = windows.iter().position(|&h| h == host.host) else {
        return empty();
    };
    if !windows[..shell].contains(&hwnd) {
        return empty();
    }
    let mut blocked: Vec<RECT> = windows[..shell]
        .iter()
        .copied()
        .filter(|&h| {
            h != hwnd
                && desktop::has_visible_surface(h)
                && !(desktop::window_pid(h) == std::process::id()
                    && desktop::class_name(h) == "PecoFence.Shadow")
        })
        .map(window::window_rect)
        .collect();
    // An excluded player is never sampled, including when its HWND is nested in WorkerW.
    for (h, r) in live_wallpaper::windows() {
        if protects_content(h) || protects_content(desktop::root_ancestor(h)) {
            blocked.push(r);
        }
    }
    let own = window::window_rect(hwnd);
    let shell_pid = desktop::window_pid(host.host);
    let visible_desktop = |x, y| {
        let hit = desktop::window_from_point(x, y);
        hit == hwnd
            || (desktop::window_pid(hit) == shell_pid
                && desktop::root_ancestor(hit) == host.host
                && matches!(
                    desktop::class_name(hit).as_str(),
                    "SysListView32" | "SHELLDLL_DefView" | "Progman" | "WorkerW"
                ))
    };
    // SAFETY: borrow a DC for this calling thread and release it within the same call.
    let dc = unsafe { GetDC(None) };
    if dc.0.is_null() {
        return empty();
    }
    let result = labels
        .iter()
        .map(|&[left, top, width, height]| {
            let mut readings = Vec::with_capacity(6);
            // The blank gutters on either side of the line's ink contain the visible material.
            // They avoid measuring the caption's own white/black pixels on the next check.
            for y in [top - 2, top + height + 1] {
                for k in [1, 2, 3] {
                    let x = left + width * k / 4;
                    if !contains(own, x, y)
                        || blocked.iter().any(|&r| contains(r, x, y))
                        || !visible_desktop(x, y)
                    {
                        continue;
                    }
                    // SAFETY: screen device coordinates, no bitmap or frame is copied.
                    let c = unsafe { GetPixel(dc, x, y) };
                    if c != u32::MAX && visible_desktop(x, y) {
                        readings.push(luminance([c as u8, (c >> 8) as u8, (c >> 16) as u8]));
                    }
                }
            }
            readings.sort_unstable_by(f32::total_cmp);
            (readings.len() >= 2).then(|| readings[readings.len() / 2])
        })
        .collect();
    // SAFETY: matches GetDC above.
    unsafe {
        ReleaseDC(None, dc);
    }
    result
}
