//! GlassGroups 0.2. One sleeping worker serves all 1 ms pointer-intent deadlines.
//! SetTimer's user-mode minimum is 10 ms. No mouse handler waits on this clock.

use crate::bindings::{CloseHandle, HWND, INFINITE, WAIT_OBJECT_0, WaitForSingleObject};
use crate::frameclock::{arm_timer, high_resolution_timer};
use std::sync::{OnceLock, mpsc};
use std::time::{Duration, Instant};

struct Wake {
    deadline: Instant,
    hwnd: isize,
    message: u32,
    wparam: usize,
    lparam: isize,
}

fn worker() -> Option<&'static mpsc::Sender<Wake>> {
    static WORKER: OnceLock<Option<mpsc::Sender<Wake>>> = OnceLock::new();
    WORKER
        .get_or_init(|| {
            let (tx, rx) = mpsc::channel::<Wake>();
            std::thread::Builder::new()
                .name("glass-hover-deadline".into())
                .spawn(move || {
                    let timer = high_resolution_timer();
                    for job in rx {
                        loop {
                            let remaining = job.deadline.saturating_duration_since(Instant::now());
                            if remaining.is_zero() {
                                break;
                            }
                            // SAFETY: this thread creates, arms, waits on and closes its own timer.
                            let waited = timer.is_some_and(|t| {
                                arm_timer(t, remaining)
                                    && unsafe {
                                        WaitForSingleObject(t, INFINITE) == WAIT_OBJECT_0 as u32
                                    }
                            });
                            if !waited {
                                std::thread::sleep(
                                    job.deadline.saturating_duration_since(Instant::now()),
                                );
                            }
                        }
                        // No Rust pointers cross this boundary. The UI checks its request id and hit
                        // target again, so a pointer that has already left cannot activate a folder.
                        super::post_message(
                            HWND(job.hwnd as *mut _),
                            job.message,
                            job.wparam,
                            job.lparam,
                        );
                    }
                    if let Some(t) = timer {
                        // SAFETY: the owning worker is finished.
                        unsafe {
                            let _ = CloseHandle(t);
                        }
                    }
                })
                .ok()?;
            Some(tx)
        })
        .as_ref()
}

pub fn prepare_hover_timer() {
    let _ = worker();
}

pub fn post_after_one_ms(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> bool {
    let deadline = Instant::now() + Duration::from_millis(1);
    worker().is_some_and(|tx| {
        tx.send(Wake {
            deadline,
            hwnd: hwnd.0 as isize,
            message,
            wparam,
            lparam,
        })
        .is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{MSG, PM_REMOVE, PeekMessageW};
    use crate::window::{WindowBuilder, WindowClass};

    #[test]
    fn one_ms_deadline_delivers_its_request_to_the_owning_window() {
        let class = WindowClass::register("GlassGroups.HoverDeadlineTest", Default::default())
            .expect("register test class");
        let win = WindowBuilder::new(&class)
            .bounds(0, 0, 1, 1)
            .create(Box::new(|_, _, _, _| None))
            .expect("create hidden window");
        let ready = crate::msg::WM_APP + 46;
        prepare_hover_timer();
        let start = Instant::now();
        assert!(post_after_one_ms(win.hwnd(), ready, 25, 93));
        let mut message = MSG::default();
        let timeout = Duration::from_secs(3);
        loop {
            // SAFETY: the hidden window, message buffer and queue belong to this test thread.
            if unsafe {
                PeekMessageW(
                    &mut message,
                    Some(win.hwnd()),
                    ready,
                    ready,
                    PM_REMOVE as u32,
                )
            }
            .as_bool()
            {
                break;
            }
            assert!(
                start.elapsed() < timeout,
                "the hover worker did not post its callback"
            );
            std::thread::sleep(Duration::from_micros(200));
        }
        assert!(start.elapsed() >= Duration::from_millis(1));
        assert_eq!((message.wParam.0, message.lParam.0), (25, 93));
    }
}
