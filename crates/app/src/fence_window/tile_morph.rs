//! Both ends of a file group's native window morph, in physical virtual-screen pixels.

use super::*;

pub(super) const OPEN_DURATION: Duration = Duration::from_millis(240);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GroupPlacement {
    pub(crate) tile: RECT,
    pub(crate) open: RECT,
}

fn dimensions(r: RECT) -> (i32, i32) {
    (r.right - r.left, r.bottom - r.top)
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

/// Fit the desired centre on each axis independently. Using twice the centre keeps the
/// choice exact on odd sizes and negative-coordinate monitors.
fn centered(center2: (i32, i32), size: (i32, i32), work: RECT) -> RECT {
    let w = size.0.clamp(1, (work.right - work.left).max(1));
    let h = size.1.clamp(1, (work.bottom - work.top).max(1));
    let x = (center2.0 - w)
        .div_euclid(2)
        .clamp(work.left, work.right - w);
    let y = (center2.1 - h)
        .div_euclid(2)
        .clamp(work.top, work.bottom - h);
    rect(x, y, w, h)
}

fn center2(r: RECT) -> (i32, i32) {
    (r.left + r.right, r.top + r.bottom)
}

fn monitor_work(r: RECT) -> RECT {
    let (x, y) = center2(r);
    monitors::query(monitors::monitor_from_point(
        x.div_euclid(2),
        y.div_euclid(2),
    ))
    .map_or(r, |m| m.work_area)
}

impl GroupPlacement {
    pub(super) fn anchored(tile: RECT, width: i32, height: i32, work: RECT) -> Self {
        let tile = centered(center2(tile), dimensions(tile), work);
        let open = centered(center2(tile), (width, height), work);
        Self { tile, open }
    }

    pub(super) fn with_open_size(self, w: i32, h: i32) -> Self {
        Self::anchored(self.tile, w, h, monitor_work(self.tile))
    }

    /// Layouts from before tile anchors existed stored the upper-left corner of a rolled
    /// group in its expanded rect. An already open group starts with its tile at its centre.
    pub(super) fn restore(
        bounds: RECT,
        saved_tile: Option<RECT>,
        rolled: bool,
        side: i32,
        h: i32,
    ) -> Self {
        let work = monitor_work(saved_tile.unwrap_or(bounds));
        let tile = saved_tile.unwrap_or_else(|| {
            if rolled {
                rect(bounds.left, bounds.top, side, side)
            } else {
                centered(center2(bounds), (side, side), work)
            }
        });
        let mut placement = Self::anchored(tile, dimensions(bounds).0, h, work);
        if !rolled && saved_tile.is_some() {
            // A user can explicitly move or resize an open group.
            placement.open = centered(center2(bounds), dimensions(bounds), work);
        }
        placement
    }

    /// While the user moves or resizes the expanded HWND retain the tile's relative
    /// centre within it, including its offset near an edge. Fractions also survive a
    /// move to a monitor with a different DPI.
    fn after_open_move(self, shown: RECT, side: i32, work: RECT) -> Self {
        if shown == self.open && dimensions(self.tile) == (side, side) {
            return self;
        }
        let map = |c: i32, start: i32, end: i32, new_start: i32, new_end: i32| {
            let relative = f64::from(c - 2 * start) / f64::from((end - start).max(1));
            2 * new_start + (relative * f64::from(new_end - new_start)).round() as i32
        };
        let (x, y) = center2(self.tile);
        let center = (
            map(x, self.open.left, self.open.right, shown.left, shown.right),
            map(y, self.open.top, self.open.bottom, shown.top, shown.bottom),
        );
        Self {
            tile: centered(center, (side, side), work),
            open: shown,
        }
    }

    fn dragged(self, shown: RECT, closed: f32, side: i32, work: RECT) -> Self {
        let before = self.at(closed);
        let scale = f64::from(side) / f64::from((self.tile.right - self.tile.left).max(1));
        let scaled = |n: i32| (f64::from(n) * scale).round() as i32;
        let tile = rect(
            shown.left + scaled(self.tile.left - before.left),
            shown.top + scaled(self.tile.top - before.top),
            side,
            side,
        );
        let (w, h) = dimensions(self.open);
        Self::anchored(tile, scaled(w), scaled(h), work)
    }

    /// One phase drives all four edges, tile artwork and content. Reversals use the last
    /// *displayed* phase, including when the next compositor frame has not arrived yet.
    pub(super) fn at(self, closed: f32) -> RECT {
        let t = f64::from(closed.clamp(0.0, 1.0));
        let edge =
            |open: i32, tile: i32| (f64::from(open) + f64::from(tile - open) * t).round() as i32;
        RECT {
            left: edge(self.open.left, self.tile.left),
            top: edge(self.open.top, self.tile.top),
            right: edge(self.open.right, self.tile.right),
            bottom: edge(self.open.bottom, self.tile.bottom),
        }
    }
}

pub(super) fn phase_tween(
    displayed: f32,
    rolled: bool,
    duration: Duration,
    curve: Curve,
    now: Instant,
) -> Tween {
    let end = rolled as u8 as f32;
    Tween::new(
        displayed,
        end,
        duration.mul_f32((displayed - end).abs()),
        curve,
        now,
    )
}

/// Use the painted square as the reference. The title underneath and the outer fifth
/// on each side of the square remain available for a caption drag at every DPI.
fn in_group_hover_center(tile: RECT, scale: f32, pt: pecofence_platform::POINT) -> bool {
    let (w, h) = dimensions(tile);
    let (left, top, width, height, _) = pecofence_render::fence_chrome::group_glass_bounds(
        w as f32 / scale, h as f32 / scale, 1.0,
    );
    let x = (pt.x - tile.left) as f32 / scale - left;
    let y = (pt.y - tile.top) as f32 / scale - top;
    (width * 0.2..width * 0.8).contains(&x) && (height * 0.2..height * 0.8).contains(&y)
}

impl FenceViewState {
    pub(super) fn group_hover_at(&self, pt: pecofence_platform::POINT) -> bool {
        // As the panel closes, only returning to the destination tile can reopen it.
        // Once folded, use the live HWND so dragging to a new position takes effect at once.
        let tile = match (self.roll_anim.as_ref(), self.group_placement) {
            (Some(_), Some(g)) => g.tile,
            _ => window::window_rect(self.hwnd),
        };
        in_group_hover_center(tile, self.scale(), pt)
    }

    /// Windows may move a held HWND between compositor frames, including a PMv2 DPI
    /// change during a caption drag. Carry both endpoints to the pointer's new monitor.
    pub(super) fn rebase_group_drag(&mut self, shown: RECT) {
        if self.group_icons_in_motion
            && let Some(g) = self.group_placement
            && g.at(self.group_phase) != shown
        {
            self.group_placement = Some(g.dragged(
                shown,
                self.group_phase,
                self.rolled_w_px(),
                monitor_work(shown),
            ));
        }
    }
    /// Icon boxes in the actual expanded content layout, in window-local DIPs. The grid
    /// and list painters add these same header, cell and scroll offsets.
    pub(super) fn group_icon_boxes(&self, now: Instant) -> (Vec<Rect>, f32) {
        if !self.group_icons_in_motion || self.browser_is_open() {
            return (Vec::new(), 0.0);
        }
        let scale = self.scale();
        let width = self.content_size_px().0 as f32 / scale;
        let layout = self.layout(width);
        let gap = self.gap_layout(width);
        let ox = self.content_x as f32 / scale;
        let oy = self.content_y as f32 / scale;
        let scrolls = layout.max_scroll(self.scroll_view_h(&layout)) > 0.0;
        let fixed_top = layout.fixed_top();
        let scroll = if self.row_metrics().is_some() {
            self.scroll_y
        } else {
            (self.scroll_y * scale).round() / scale
        };
        let icons = self
            .items
            .iter()
            .take(pecofence_render::fence_chrome::GROUP_PREVIEW_COUNT)
            .enumerate()
            .map(|(i, item)| {
                let cell = layout.cell(i);
                let (x, y) = self.item_motion.get(&item.id).map_or_else(
                    || self.rest_origin(i, &cell, gap.as_ref()),
                    |m| (m.x.value_at(now), m.y.value_at(now)),
                );
                let (left, top, size) = match &layout {
                    ItemLayout::Grid(grid) => {
                        let size = self.icon_size as f32 * self.zoom_icon;
                        (x + (cell.w - size) * 0.5, y + grid.metrics.icon_top, size)
                    }
                    ItemLayout::Rows { metrics, .. } => (
                        self.columns_at(width, scrolls).name_x,
                        y + metrics.header_h + (cell.h - metrics.icon) * 0.5,
                        metrics.icon,
                    ),
                };
                Rect::from_xywh(ox + left, oy + top - scroll, size, size)
            })
            .collect();
        (icons, oy + fixed_top)
    }

    pub(super) fn grid_icon_scale(&self, index: usize, id: ItemId, now: Instant) -> f32 {
        if self.group_icons_in_motion && index < pecofence_render::fence_chrome::GROUP_PREVIEW_COUNT
        {
            0.0
        } else {
            self.launch_scale(id, now)
        }
    }

    /// Reconcile the places a drag or resize chose. Passing hover rectangles never become
    /// an anchor. A reversal always samples exactly the same pair of endpoints.
    pub(super) fn group_bounds(&self, shown: RECT) -> Option<GroupPlacement> {
        if !self.uses_group_tile() {
            return None;
        }
        if self.roll_anim.is_some() && self.group_placement.is_some() {
            return self.group_placement;
        }
        let side = self.rolled_w_px();
        let work = monitor_work(shown);
        let placement = if self.rolled_up {
            let tile = rect(shown.left, shown.top, side, side);
            GroupPlacement::anchored(tile, self.expanded_w_px, self.expanded_h_px, work)
        } else if let Some(last) = self.group_placement {
            last.after_open_move(shown, side, work)
        } else {
            GroupPlacement {
                tile: centered(center2(shown), (side, side), work),
                open: shown,
            }
        };
        Some(placement)
    }
}

impl FenceWindow {
    pub(crate) fn is_group_tile(&self) -> bool {
        self.view
            .try_borrow()
            .ok()
            .is_some_and(|v| v.as_ref().is_some_and(FenceViewState::uses_group_tile))
    }
    pub(crate) fn group_bounds(&self) -> Option<GroupPlacement> {
        self.view
            .try_borrow()
            .ok()?
            .as_ref()?
            .group_bounds(self.rect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_middle_of_the_painted_square_opens_at_each_scale() {
        for scale in [1.0_f32, 1.25, 1.5, 2.0] {
            let side = (96.0 * scale).round() as i32;
            let tile = rect(-1536, 117, side, side);
            let hit = |x: f32, y: f32| in_group_hover_center(tile, scale, pecofence_platform::POINT {
                x: tile.left + (x * scale).round() as i32,
                y: tile.top + (y * scale).round() as i32,
            });
            for (x,y) in [(48.,37.), (29.,18.), (67.,56.), (48.,48.)] {
                assert!(hit(x,y), "center {x},{y} at {scale}");
            }
            for (x,y) in [(20.,37.), (77.,37.), (48.,8.), (48.,66.), (48.,87.),
                           (17.,8.), (77.,66.), (1.,37.), (48.,100.)] {
                assert!(!hit(x,y), "drag zone {x},{y} at {scale}");
            }
        }
    }

    #[test]
    fn all_four_edges_open_from_the_actual_tile_center_and_retrace_the_same_pixels() {
        let tile = rect(800, 440, 96, 96);
        let g = GroupPlacement::anchored(tile, 560, 320, rect(0, 0, 1920, 1040));
        assert_eq!(g.open, rect(568, 328, 560, 320));
        assert_eq!(g.at(1.0), tile);
        assert_eq!(g.at(0.5), rect(684, 384, 328, 208));
        assert_eq!(g.at(0.0), g.open);
        for i in 0..=100 {
            let step = g.at(i as f32 / 100.0);
            assert_eq!(center2(step), center2(tile));
        }
    }

    #[test]
    fn each_work_area_edge_only_shifts_its_constrained_axis() {
        let work = rect(-1920, 40, 1920, 1000);
        for (x, y, ex, ey) in [
            (-1904, 60, -1920, 40),
            (-112, 60, -560, 40),
            (-1904, 928, -1920, 720),
            (-112, 928, -560, 720),
            (-1904, 440, -1920, 328),
            (-900, 928, -1132, 720),
        ] {
            let tile = rect(x, y, 96, 96);
            let g = GroupPlacement::anchored(tile, 560, 320, work);
            assert_eq!(g.open, rect(ex, ey, 560, 320));
            assert_eq!(g.at(1.0), tile);
            for i in 0..=40 {
                let r = g.at(i as f32 / 40.0);
                assert!(
                    r.left >= work.left
                        && r.top >= work.top
                        && r.right <= work.right
                        && r.bottom <= work.bottom
                );
            }
        }
        let tiny = rect(10, 20, 400, 210);
        let g = GroupPlacement::anchored(rect(80, 60, 120, 120), 700, 400, tiny);
        assert_eq!(g.open, tiny);
        let odd = GroupPlacement::anchored(rect(-1050, 100, 121, 121), 700, 400, work);
        assert_eq!(center2(odd.open), (-1980, 480)); // x is half a physical pixel left; y is clamped.
    }

    #[test]
    fn reverse_twice_between_frames_preserves_the_last_displayed_geometry_and_artwork_phase() {
        let g = GroupPlacement::anchored(rect(800, 440, 96, 96), 560, 320, rect(0, 0, 1920, 1040));
        let t = Instant::now();
        let open = phase_tween(1.0, false, OPEN_DURATION, Curve::EaseOut, t);
        let first_frame = 1.0 - open.value_at(t + Duration::from_micros(16_667));
        assert!((0.108..=0.118).contains(&first_frame));
        let drawn = open.value_at(t + Duration::from_millis(120));
        let drawn_rect = g.at(drawn);
        let leave = t + Duration::from_millis(130);
        let close = phase_tween(drawn, true, motion::FAST, Curve::Smooth, leave);
        assert_eq!(g.at(close.value_at(leave)), drawn_rect);
        assert_eq!(close.value_at(leave), drawn);
        let again = leave + Duration::from_millis(14);
        let last_close = close.value_at(again);
        let reopen = phase_tween(last_close, false, OPEN_DURATION, Curve::EaseOut, again);
        assert_eq!(g.at(reopen.value_at(again)), g.at(last_close));
        assert_eq!(reopen.value_at(again), last_close);
        assert!(reopen.value_at(again + Duration::from_millis(16)) < last_close);
        assert_eq!(
            g.at(reopen.value_at(again + Duration::from_secs(1))),
            g.open
        );
        let reduced = phase_tween(last_close, true, Duration::ZERO, Curve::Smooth, again);
        assert!(reduced.is_done(again));
        assert_eq!(g.at(reduced.value_at(again)), g.tile);
    }

    #[test]
    fn dragging_an_open_or_morphing_group_across_dpi_scales_preserves_the_grabbed_tile() {
        let from =
            GroupPlacement::anchored(rect(800, 440, 96, 96), 560, 320, rect(0, 0, 1920, 1040));
        let work = rect(-2560, 0, 2560, 1600);
        let new_open = rect(-1700, 400, 840, 480);
        let moved = from.after_open_move(new_open, 144, work);
        assert_eq!(moved.tile, rect(-1352, 568, 144, 144));
        let moved_midway = from.dragged(moved.at(0.5), 0.5, 144, work);
        assert_eq!(moved_midway, moved);
    }
}
