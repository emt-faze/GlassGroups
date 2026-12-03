//! In-place folder navigation for GlassGroups. The breadcrumb remembers each visited page;
//! the fence owns the current directory, its watcher, selection, icons and Shell actions.

use super::*;
use model::{Hit, Layout};

mod draw;
mod input;
mod model;

pub(super) use input::on_message;
struct Parent {
    name: String,
    path: Option<PathBuf>,
    key: Option<ItemKey>,
    first: usize,
}

#[derive(Default)]
pub(super) struct FolderBrowser {
    parents: Vec<Parent>,
    current: Option<PathBuf>,
    current_key: Option<ItemKey>,
    first: usize,
    hover: Option<Hit>,
    press: Option<(Hit, (i32, i32))>,
    crumb_widths: Vec<f32>,
    wheel: i32,
    pub(super) new_page: bool,
    root_scroll: Option<f32>,
}

impl FenceWindow {
    /// Ignore navigation that completed after closing the group or switching tabs.
    pub(crate) fn accepts_group_page(&self, fence: FenceId) -> bool {
        desktop::is_visible(self.hwnd())
            && self.view.try_borrow().ok().is_some_and(|guard| {
                guard
                    .as_ref()
                    .is_some_and(|v| !v.retired && v.active == fence && !v.roll_target())
            })
    }

    /// AppState has accepted the directory change, but the fence still shows the page being left.
    /// Keep its breadcrumb label and scroll position until the user goes back.
    pub(crate) fn remember_folder_parent(&self, target: Option<&Path>) {
        self.with_view(|v| {
            // The Shell can restore the actual spelling of a legacy case-folded item path.
            let key = |p: &Path| ItemKey::from_path(&p.to_string_lossy());
            let previous = v.portal_folder.as_deref().map(key);
            let requested = target.map(key);
            if previous == requested {
                return;
            }
            let b = &mut v.folder_browser;
            if let Some(depth) = b.parents.iter().position(|page| page.key == requested) {
                b.first = b.parents[depth].first;
                b.parents.truncate(depth);
            } else if requested.is_some() {
                let name = if b.parents.is_empty() {
                    b.root_scroll = Some(v.scroll_y);
                    v.tabs
                        .iter()
                        .find(|tab| tab.id == v.active)
                        .map_or_else(|| v.title.clone(), |tab| tab.title.clone())
                } else {
                    b.current.as_deref().and_then(Path::file_name).map_or_else(
                        || v.title.clone(),
                        |leaf| leaf.to_string_lossy().into_owned(),
                    )
                };
                b.parents.push(Parent {
                    name,
                    path: v.portal_folder.clone(),
                    key: previous,
                    first: b.first,
                });
                b.first = 0;
            } else {
                b.parents.clear();
                b.first = 0;
            }
            b.current = target.map(Path::to_owned);
            b.current_key = requested;
            b.hover = None;
            b.press = None;
            b.wheel = 0;
            b.new_page = true;
            b.crumb_widths = b
                .parents
                .iter()
                .map(|p| model::label_width(&p.name))
                .collect();
            if let Some(current) = target.and_then(Path::file_name) {
                b.crumb_widths
                    .push(model::label_width(&current.to_string_lossy()));
            } else if !b.parents.is_empty() {
                b.crumb_widths.push(model::label_width(&v.title));
            }
            window::kill_timer(v.hwnd, TIMER_HOVER_SELECT);
            v.hide_tip_now("folder browser navigation");
        });
    }
}

fn reveal(first: &mut usize, i: usize, visible: usize) {
    if i < *first {
        *first = i;
    } else if i >= *first + visible {
        *first = i + 1 - visible;
    }
}

impl FenceViewState {
    pub(super) fn reset_group_browser(&mut self) {
        self.folder_browser = FolderBrowser::default();
    }

    /// Starting a roll returns a temporary browsing session to its own group.
    pub(super) fn leave_group_folders(&self) {
        if self.uses_group_tile() || !self.folder_browser.parents.is_empty() {
            self.queue.push(Command::GroupFolderHome(self.active));
        }
    }

    pub(super) fn browser_is_open(&self) -> bool {
        !self.folder_browser.parents.is_empty() && !self.rolled_up
    }

    /// Reveal a refreshed page on this same surface, with pointer input live throughout.
    pub(super) fn show_new_folder_page(&mut self) {
        if !std::mem::take(&mut self.folder_browser.new_page) {
            return;
        }
        if self.folder_browser.parents.is_empty()
            && let Some(scroll) = self.folder_browser.root_scroll.take()
        {
            self.scroll_y = scroll;
        }
        if !self.content_swap_shows() {
            return;
        }
        let visual = &self.content_panel.visual;
        let _ = self.motion.stop(visual, Prop::Opacity);
        visual.set_opacity(0.80);
        if self
            .motion
            .fade_to(visual, 1.0, motion::FASTER, Curve::Decelerate)
            .is_err()
        {
            visual.set_opacity(1.0);
        }
    }

    /// A watcher may return a vanished subfolder to its root outside the normal navigation path.
    pub(super) fn reconcile_browser_folder(&mut self, actual: Option<&Path>) {
        if !self.folder_browser.parents.is_empty()
            && self.folder_browser.current.as_deref() != actual
            && self.folder_browser.current_key
                != actual.map(|p| ItemKey::from_path(&p.to_string_lossy()))
        {
            self.reset_group_browser();
        }
    }

    pub(super) fn reveal_browser_item(&mut self, i: usize) -> bool {
        if !self.browser_is_open() {
            return false;
        }
        let visible = self.browser_layout().visible_rows();
        reveal(&mut self.folder_browser.first, i, visible);
        true
    }

    pub(super) fn browser_screen_rect(&self, i: usize, label: bool) -> RECT {
        let layout = self.browser_layout();
        let scale = self.scale();
        let p = window::client_to_screen(
            self.hwnd,
            pecofence_platform::POINT {
                x: self.content_x,
                y: self.content_y,
            },
        );
        let y = model::HEADER + (i as f32 - self.folder_browser.first as f32) * model::ROW;
        let inset = if label { 56.0 } else { 10.0 };
        RECT {
            left: p.x + (inset * scale).round() as i32,
            right: p.x + ((layout.width - 8.0) * scale).round() as i32,
            top: p.y + (y * scale).round() as i32,
            bottom: p.y + ((y + model::ROW) * scale).round() as i32,
        }
    }

    fn browser_layout(&self) -> Layout {
        let (w, h) = self.content_size_px();
        let scale = self.scale();
        Layout::new(w as f32 / scale, h as f32 / scale)
    }

    fn browser_point(&self, x: i32, y: i32) -> (f32, f32) {
        let scale = self.scale();
        (
            (x - self.content_x) as f32 / scale,
            (y - self.content_y) as f32 / scale,
        )
    }

    fn browser_hit(&self, x: i32, y: i32) -> Option<Hit> {
        let b = &self.folder_browser;
        if b.parents.is_empty() {
            return None;
        }
        let layout = self.browser_layout();
        let visible = layout.visible_rows();
        layout.hit(
            self.browser_point(x, y),
            &b.crumb_widths,
            b.first.min(self.items.len().saturating_sub(visible)),
            self.items.len(),
        )
    }

    pub(super) fn browser_item_at(&self, x: i32, y: i32) -> Option<usize> {
        match self.browser_hit(x, y) {
            Some(Hit::Item(i)) => Some(i),
            _ => None,
        }
    }

    /// The breadcrumb navigates. Only the page below it accepts drops into the current folder.
    pub(super) fn browser_navigation_at(&self, x: i32, y: i32) -> bool {
        if !self.browser_is_open() || self.browser_hit(x, y).is_none() {
            return false;
        }
        self.browser_point(x, y).1 < model::HEADER
    }

    fn row_action(&self, hit: Hit) -> Option<Command> {
        let fence = self.active;
        match hit {
            Hit::Back => Some(Command::PortalUp(fence)),
            Hit::Crumb(0) => Some(Command::GroupFolderHome(fence)),
            Hit::Crumb(i) => self
                .folder_browser
                .parents
                .get(i)?
                .path
                .clone()
                .map(|path| Command::PortalEnter { fence, path }),
            _ => None,
        }
    }
}
