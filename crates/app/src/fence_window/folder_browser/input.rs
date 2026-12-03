use super::*;
use handler::HandlerCtx;

pub(in crate::fence_window) fn on_message(
    h: &HandlerCtx,
    hwnd: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> Option<isize> {
    if !matches!(
        message,
        msg::WM_MOUSEMOVE
            | msg::WM_MOUSELEAVE
            | msg::WM_NCMOUSEMOVE
            | msg::WM_LBUTTONDOWN
            | msg::WM_LBUTTONUP
            | msg::WM_LBUTTONDBLCLK
            | msg::WM_RBUTTONDOWN
            | msg::WM_MBUTTONDOWN
            | msg::WM_MOUSEWHEEL
            | msg::WM_KEYDOWN
            | msg::WM_SYSKEYDOWN
            | msg::WM_CAPTURECHANGED
            | msg::WM_ENTERMENULOOP
            | msg::WM_ENTERSIZEMOVE
            | msg::WM_CANCELMODE
    ) {
        return None;
    }
    let mut guard = h.view.try_borrow_mut().ok()?;
    let v = guard.as_mut()?;
    let x = msg::lo_i16(lparam);
    let y = msg::hi_i16(lparam);
    if matches!(message, msg::WM_CAPTURECHANGED | msg::WM_CANCELMODE) {
        v.folder_browser.press = None;
        return None;
    }
    if !v.browser_is_open() || v.roll_anim.is_some() {
        return None;
    }
    match message {
        msg::WM_MOUSELEAVE | msg::WM_NCMOUSEMOVE => {
            if v.folder_browser.hover.take().is_some() {
                let _ = v.redraw_content();
            }
            None
        }
        msg::WM_MOUSEMOVE => {
            // A file row press still becomes the fence's usual OLE drag.
            if v.drag.is_some()
                || v.rbutton_press.is_some()
                || v.marquee.is_some()
                || v.tab_drag.is_some()
                || v.remote_drag.is_some()
                || v.ole_drag
            {
                return None;
            }
            let hit = v.browser_hit(x, y);
            if hit.is_none() && v.folder_browser.press.is_none() {
                return None;
            }
            if !v.mouse_inside {
                h.queue.push(Command::PortalPointerIn(v.active));
            }
            v.set_mouse_inside(true);
            if v.peeking {
                window::kill_timer(hwnd, TIMER_PEEK_CLOSE);
            }
            window::track_mouse_leave(hwnd);
            if v.folder_browser.hover != hit {
                v.folder_browser.hover = hit;
                let _ = v.redraw_content();
            }
            Some(0)
        }
        msg::WM_LBUTTONDOWN => {
            let hit = v.browser_hit(x, y)?;
            if matches!(hit, Hit::Item(_)) {
                return None;
            }
            v.folder_browser.press = Some((hit, (x, y)));
            v.cancel_pending_rename();
            v.hide_tip_now("folder browser press");
            if hit == Hit::Blank {
                v.selected.clear();
                v.anchor_index = None;
                let _ = v.redraw_content();
            }
            drop(guard);
            handler::focus_session(&h.view, hwnd);
            window::set_capture(hwnd);
            h.queue.push(Command::RaiseFence(hwnd));
            Some(0)
        }
        msg::WM_LBUTTONUP => {
            let (pressed, (px, py)) = v.folder_browser.press.take()?;
            let (dx, dy) = window::drag_threshold();
            let action = (v.browser_hit(x, y) == Some(pressed)
                && (x - px).abs() <= dx
                && (y - py).abs() <= dy)
                .then(|| v.row_action(pressed))
                .flatten();
            drop(guard);
            if window::get_capture() == hwnd {
                window::release_capture();
            }
            if let Some(cmd) = action {
                h.queue.push(cmd);
            }
            Some(0)
        }
        // The first press already opened the row. A fast second press may now be over a file
        // on an entirely different page; it must never be treated as a new open.
        msg::WM_LBUTTONDBLCLK if v.browser_hit(x, y).is_some() => Some(0),
        msg::WM_MOUSEWHEEL => {
            let mouse = window::screen_to_client(hwnd, pecofence_platform::POINT { x, y });
            let layout = v.browser_layout();
            if v.browser_hit(mouse.x, mouse.y).is_none() || wparam & msg::MK_CONTROL as usize != 0 {
                return None;
            }
            let b = &mut v.folder_browser;
            // Touchpads contribute partial deltas; three lines at 120 is the Windows default.
            let lines = h.behavior.wheel_lines.get();
            let lines = if lines == u32::MAX {
                layout.visible_rows() as i32
            } else {
                lines.min(120) as i32
            };
            b.wheel += (msg::hi_u16(wparam) as u16 as i16 as i32) * lines;
            let steps = b.wheel / msg::WHEEL_DELTA;
            b.wheel %= msg::WHEEL_DELTA;
            if steps != 0 {
                b.first = b
                    .first
                    .saturating_add_signed(-(steps as isize))
                    .min(v.items.len().saturating_sub(layout.visible_rows()));
                v.folder_browser.hover = v.browser_hit(mouse.x, mouse.y);
                let _ = v.redraw_content();
            }
            Some(0)
        }
        msg::WM_KEYDOWN | msg::WM_SYSKEYDOWN => browser_key(v, wparam as u32, lparam).then_some(0),
        _ => None,
    }
}

fn browser_key(v: &mut FenceViewState, key: u32, lparam: isize) -> bool {
    if window::key_down(msg::VK_CONTROL) || v.drag.is_some() || v.renaming.is_some() {
        return false;
    }
    const BACK: u32 = 0x08;
    const PAGE_UP: u32 = 0x21;
    const PAGE_DOWN: u32 = 0x22;
    const END: u32 = 0x23;
    const HOME: u32 = 0x24;
    const LEFT: u32 = 0x25;
    const UP: u32 = 0x26;
    const RIGHT: u32 = 0x27;
    const DOWN: u32 = 0x28;
    let alt = window::key_down(msg::VK_MENU);
    if matches!(key, BACK | LEFT | msg::VK_ESCAPE) || (key == UP && alt) {
        if lparam & (1 << 30) == 0 {
            v.focus_visible = true;
            v.queue.push(Command::PortalUp(v.active));
        }
        return true;
    }
    if alt {
        return false;
    }
    if key == RIGHT {
        if lparam & (1 << 30) == 0
            && let Some(it) = v
                .anchor_index
                .and_then(|i| v.items.get(i))
                .filter(|it| it.is_folder)
        {
            v.queue.push(Command::PortalEnter {
                fence: v.active,
                path: it.path.clone(),
            });
        }
        return true;
    }
    if !matches!(key, UP | DOWN | HOME | END | PAGE_UP | PAGE_DOWN) {
        return false;
    }
    if v.items.is_empty() {
        return true;
    }
    let page = v.browser_layout().visible_rows();
    let last = v.items.len() - 1;
    let cur = v.anchor_index.unwrap_or(0).min(last);
    let next = match key {
        HOME => 0,
        END => last,
        PAGE_UP => cur.saturating_sub(page),
        PAGE_DOWN => (cur + page).min(last),
        UP => cur.saturating_sub(1),
        DOWN if v.anchor_index.is_some() => (cur + 1).min(last),
        _ => 0,
    };
    // Retain Explorer's Shift range, Ctrl and keyboard focus rules on the real file selection.
    let mode = if window::key_down(msg::VK_SHIFT) {
        CursorMode::Extend
    } else {
        CursorMode::Select
    };
    v.cursor_to(next, mode);
    let _ = v.redraw_content();
    true
}
