//! Shared hit targets for a manually navigated folder page, in device-independent pixels.
pub(super) const HEADER: f32 = 44.0;
pub(super) const ROW: f32 = 44.0;
const BACK_WIDTH: f32 = 44.0;

pub(super) fn label_width(name: &str) -> f32 {
    let text: f32 = name
        .chars()
        .map(|c| if c.is_ascii() { 7.6 } else { 14.0 })
        .sum();
    (text + 28.0).clamp(48.0, 150.0)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Hit {
    Back,
    Crumb(usize),
    Item(usize),
    Blank,
}

pub(super) struct Layout {
    pub width: f32,
    pub height: f32,
}

impl Layout {
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    pub fn visible_rows(&self) -> usize {
        (((self.height - HEADER) / ROW).floor() as usize).max(1)
    }

    /// (depth, left, right). Keep the root reachable when the middle of a long path is elided.
    pub fn crumbs(&self, widths: &[f32]) -> Vec<(usize, f32, f32)> {
        let Some((&last, ancestors)) = widths.split_last() else {
            return Vec::new();
        };
        let room = (self.width - BACK_WIDTH - 8.0).max(0.0);
        let depth = ancestors.len();
        if depth == 0 || room < 92.0 {
            return vec![(depth, BACK_WIDTH, BACK_WIDTH + room.min(last))];
        }
        let root = ancestors[0].min((room * 0.45).max(44.0));
        let tail = last.min(room - root);
        let mut left = BACK_WIDTH;
        let mut visible = vec![(0, left, left + root)];
        left += root;
        let mut budget = room - root - tail;
        let mut first = depth;
        while first > 1 && ancestors[first - 1] <= budget {
            first -= 1;
            budget -= ancestors[first];
        }
        for (level, &width) in ancestors.iter().enumerate().skip(first) {
            visible.push((level, left, left + width));
            left += width;
        }
        visible.push((depth, left, left + tail));
        visible
    }

    pub fn hit(&self, p: (f32, f32), widths: &[f32], first: usize, count: usize) -> Option<Hit> {
        let (x, y) = p;
        if x < 0.0 || x >= self.width || y < 0.0 || y >= self.height {
            return None;
        }
        if y < HEADER {
            return Some(if x < BACK_WIDTH {
                Hit::Back
            } else {
                self.crumbs(widths)
                    .into_iter()
                    .find(|(_, l, r)| x >= *l && x < *r)
                    .map_or(Hit::Blank, |(d, _, _)| Hit::Crumb(d))
            });
        }
        let row = first + ((y - HEADER) / ROW) as usize;
        Some(if row < count {
            Hit::Item(row)
        } else {
            Hit::Blank
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_paths_leave_noninteractive_space_after_the_current_folder() {
        let layout = Layout::new(560.0, 270.0);
        let widths = [label_width("课程"), label_width("本周练习")];
        let crumbs = layout.crumbs(&widths);
        assert!(crumbs.last().unwrap().2 < 240.0);
        assert_eq!(layout.hit((300.0, 20.0), &widths, 0, 2), Some(Hit::Blank));
    }

    #[test]
    fn rows_use_the_whole_page_width_and_keep_ancestors_and_back_reachable() {
        for width in [180.0, 520.0] {
            let layout = Layout::new(width, 236.0);
            let sizes = &[75.0; 10];
            for x in [8.0, width * 0.45, width - 8.0] {
                assert_eq!(
                    layout.hit((x, HEADER + ROW + 1.0), sizes, 4, 12),
                    Some(Hit::Item(5))
                );
                assert_eq!(
                    layout.hit((x, HEADER + ROW + 1.0), sizes, 0, 1),
                    Some(Hit::Blank)
                );
            }
            assert_eq!(layout.hit((18.0, 18.0), sizes, 0, 0), Some(Hit::Back));
            assert_eq!(layout.crumbs(sizes).last().unwrap().0, 9);
        }
        let layout = Layout::new(520.0, 236.0);
        let sizes = &[75.0; 10];
        assert_eq!(layout.crumbs(sizes).first().unwrap().0, 0);
        assert_eq!(layout.hit((52.0, 18.0), sizes, 0, 12), Some(Hit::Crumb(0)));
    }
}
