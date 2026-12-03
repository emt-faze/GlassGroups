//! Local contrast for names on the real desktop. Static samples come from the mapped
//! monitor image. When a player exposes no frame, a worker probes only visible blank
//! points of this app's desktop surface and returns luminances.
use super::*;
use pecofence_core::caption::{dark_ink, luminance};
use std::sync::{OnceLock, mpsc};

pub(super) const TIMER: usize = 64;
pub(super) const READY: u32 = msg::WM_APP + 47;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Label {
    Tile,
    Item(ItemId),
    Crumb(usize),
    Empty,
}

type Area = [i32; 4];
type Request = (Label, Area);
type Reply = (Vec<(Request, Option<f32>)>, Option<bool>);
struct Job {
    hwnd: isize,
    labels: Vec<Request>,
    answer: mpsc::Sender<Reply>,
}

fn worker() -> Option<&'static mpsc::Sender<Job>> {
    static WORKER: OnceLock<Option<mpsc::Sender<Job>>> = OnceLock::new();
    WORKER
        .get_or_init(|| {
            let (tx, rx) = mpsc::channel::<Job>();
            std::thread::Builder::new()
                .name("group-label-contrast".into())
                .spawn(move || {
                    for job in rx {
                        let hwnd = HWND(job.hwnd as *mut core::ffi::c_void);
                        let areas: Vec<_> = job.labels.iter().map(|x| x.1).collect();
                        let measured =
                            pecofence_platform::desktop_contrast::visible_label_luminances(
                                hwnd, &areas,
                            );
                        let fallback = if measured.iter().any(Option::is_none) {
                            pecofence_platform::shell_icons::desktop_caption_dark()
                        } else {
                            None
                        };
                        let values = job.labels.into_iter().zip(measured).collect();
                        if job.answer.send((values, fallback)).is_ok() {
                            window::post_message(hwnd, READY, 0, 0);
                        }
                    }
                })
                .ok()
                .map(|_| tx)
        })
        .as_ref()
}

struct Choice {
    dark: bool,
    area: Area,
    source: usize,
}
#[derive(Default)]
pub(super) struct CaptionCache {
    chosen: HashMap<Label, Choice>,
    probing: HashMap<Label, Area>,
    pending: Option<mpsc::Receiver<Reply>>,
    timer: bool,
}

fn sample_luminance(image: &Image) -> Option<f32> {
    let mut ys: Vec<_> = image
        .bgra
        .chunks_exact(4)
        .step_by((image.bgra.len() / 4 / 81).max(1))
        .map(|p| luminance([p[2], p[1], p[0]]))
        .collect();
    ys.sort_unstable_by(f32::total_cmp);
    ys.get(ys.len() / 2).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_labels_on_one_monitor_pick_opposite_inks_at_their_actual_positions() {
        let mut scene = Image::solid(160, 60, [244; 3]);
        for row in scene.bgra.chunks_exact_mut(160 * 4) {
            for pixel in row[..80 * 4].chunks_exact_mut(4) {
                pixel[..3].fill(10);
            }
        }
        let monitors = [MonitorBackdrop {
            left: -40,
            top: 8,
            width: 160,
            height: 60,
            downscale: 1,
            image: scene,
            gpu: None,
        }];
        let media =
            |x| pecofence_render::liquid_glass::foreground_sample(&monitors, [x, 28, 34, 14]);
        assert!(!dark_ink(sample_luminance(&media(-23)), None));
        assert!(dark_ink(sample_luminance(&media(67)), None));
        assert!(sample_luminance(&Image::default()).is_none());
    }
}

impl FenceViewState {
    pub(super) fn group_label_frame(&self, tile: bool) {
        let mut choices = self.caption_inks.borrow_mut();
        choices
            .probing
            .retain(|key, _| (*key == Label::Tile) != tile);
        if choices.chosen.len() > 1024 {
            choices.chosen.clear();
        }
    }

    /// rect is in the coordinate space of the surface on which the lettering is laid out.
    pub(super) fn group_caption_dark(&self, key: Label, rect: Rect) -> Option<bool> {
        if !self.theme.borderless_groups
            || !self.uses_group_tile()
            || self.behavior.label_color.get() != pecofence_core::LabelColor::Auto
        {
            return None;
        }
        let (mut x, mut y, _, _) = self.backdrop_area();
        if key != Label::Tile {
            x += self.content_x;
            y += self.content_y;
        }
        let scale = self.scale();
        let area = [
            x + (rect.left * scale).round() as i32,
            y + (rect.top * scale).round() as i32,
            (rect.width() * scale).round().max(1.) as i32,
            (rect.height() * scale).round().max(1.) as i32,
        ];
        let live_frame = self.live_frame();
        let live_sample = live_frame.and_then(|f| f.sample.as_ref());
        let centre = (area[0] + area[2] / 2, area[1] + area[3] / 2);
        let unreadable = self.backdrops.unreadable.iter().any(|r| {
            centre.0 >= r.left && centre.0 < r.right && centre.1 >= r.top && centre.1 < r.bottom
        });
        let has_still = !unreadable
            && live_frame.is_none()
            && self.backdrops.acrylic.iter().any(|b| {
                b.image.width > 0
                    && centre.0 >= b.left
                    && centre.0 < b.left + b.width
                    && centre.1 >= b.top
                    && centre.1 < b.top + b.height
            });
        let source = live_sample
            .map(|image| Rc::as_ptr(image) as usize)
            .or_else(|| has_still.then(|| Rc::as_ptr(&self.backdrops) as usize));
        let mut cache = self.caption_inks.borrow_mut();
        let previous = cache.chosen.get(&key).map(|c| c.dark);
        if let Some(source) = source {
            if let Some(c) = cache
                .chosen
                .get(&key)
                .filter(|c| c.source == source && c.area == area)
            {
                return Some(c.dark);
            }
            let sample = self
                .live_glass()
                .and_then(|g| g.sample_under(area))
                .unwrap_or_else(|| {
                    pecofence_render::liquid_glass::foreground_sample(&self.backdrops.acrylic, area)
                });
            let dark = dark_ink(sample_luminance(&sample), previous);
            cache.chosen.insert(key, Choice { dark, area, source });
            return Some(dark);
        }
        if !self.behavior.floating.get() {
            cache.probing.insert(key, area);
            if !cache.timer {
                cache.timer = true;
                window::set_timer(self.hwnd, TIMER, 60);
            }
        }
        Some(previous.unwrap_or(false))
    }

    pub(super) fn check_caption_samples(&mut self, next: bool) {
        let mut cache = self.caption_inks.borrow_mut();
        let mut changed = false;
        if let Some(result) = cache.pending.as_ref().and_then(|rx| rx.try_recv().ok()) {
            cache.pending = None;
            for ((key, area), sample) in result.0 {
                if cache.probing.get(&key) != Some(&area) {
                    continue;
                }
                let previous = cache.chosen.get(&key).map(|c| c.dark);
                let dark = dark_ink(sample, previous.or(result.1));
                changed |= dark != previous.unwrap_or(false);
                cache.chosen.insert(
                    key,
                    Choice {
                        dark,
                        source: 0,
                        area,
                    },
                );
            }
        }
        if next {
            if cache.probing.is_empty() || !self.theme.borderless_groups {
                window::kill_timer(self.hwnd, TIMER);
                cache.timer = false;
            } else {
                window::set_timer(self.hwnd, TIMER, 900);
                if cache.pending.is_none()
                    && !self.behavior.floating.get()
                    && desktop::is_visible(self.hwnd)
                    && !desktop::is_cloaked(self.hwnd)
                    && let Some(worker) = worker()
                {
                    let (tx, rx) = mpsc::channel();
                    let labels = cache.probing.iter().map(|(&k, &a)| (k, a)).collect();
                    if worker
                        .send(Job {
                            hwnd: self.hwnd.0 as isize,
                            labels,
                            answer: tx,
                        })
                        .is_ok()
                    {
                        cache.pending = Some(rx);
                    }
                }
            }
        }
        drop(cache);
        if changed {
            let _ = self.redraw();
        }
    }
}
