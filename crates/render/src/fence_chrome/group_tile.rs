//! The compact native file group. These pictures use the same shell extraction and GPU
//! bitmap cache as the expanded grid.

use super::*;

pub const GROUP_TILE_DIP: f32 = 96.0;
pub const GROUP_PREVIEW_COUNT: usize = 9;

// The closed HWND is still a full 96 DIP hit target. A separate label sits underneath the
// square glass face, leaving enough air for a third row of miniature icons.
fn compact_face(side: f32) -> Rect {
    let edge = (side * 0.755).round();
    Rect::from_xywh(((side - edge) * 0.5).round(), 1.0, edge, edge)
}

/// The same local DIP face and corner radius for Direct2D paint and the composition clip.
pub fn group_glass_bounds(w: f32, h: f32, closed: f32) -> (f32, f32, f32, f32, f32) {
    let side = w.min(h).min(GROUP_TILE_DIP).max(1.0);
    let face = compact_face(side);
    let t = closed.clamp(0.0, 1.0);
    let x = face.left * t;
    let y = face.top * t;
    let width = (w - (side - face.width()) * t).max(0.0);
    let height = (h - (side - face.height()) * t).max(0.0);
    let radius = crate::group_visuals::surface_radius([x, y, width, height]);
    (x, y, width, height, radius)
}

pub struct GroupTileIcon {
    pub key: String,
    pub image: Option<Rc<Image>>,
    pub failed: bool,
    /// Exact expanded icon box in window-local DIPs, including header, rail and scrolling.
    pub grid_box: Option<Rect>,
}

fn icon_box(side: f32, index: usize, target: Option<Rect>, closed: f32) -> Rect {
    let face = compact_face(side);
    let icon = (face.width() * 0.205).round().max(1.0);
    let gap = (face.width() * 0.038).round().max(1.0);
    let pad = ((face.width() - 3.0 * icon - 2.0 * gap) * 0.5).round();
    let x = face.left + pad + (index % 3) as f32 * (icon + gap);
    let y = face.top + pad + (index / 3) as f32 * (icon + gap);
    let small = Rect::from_xywh(x, y, icon, icon);
    let Some(open) = target else {
        return small;
    };
    let lerp = |a: f32, b: f32| a + (b - a) * closed;
    Rect {
        left: lerp(open.left, small.left),
        top: lerp(open.top, small.top),
        right: lerp(open.right, small.right),
        bottom: lerp(open.bottom, small.bottom),
    }
}

/// Cross-fade near the compact end of the window's size tween, once the miniature columns
/// fit. Reversing the roll samples the same curve in the other direction.
pub fn group_preview_alpha(roll: f32) -> f32 {
    let t = ((roll - 0.62) / 0.38).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A scoped Direct2D opacity layer. It fades the header's text, tabs and glass controls
/// together while the wallpaper-derived plate remains at its own opacity.
pub(super) struct HeaderLayer(b::ID2D1DeviceContext);

impl HeaderLayer {
    pub(super) fn new(session: &DrawingSession<'_>, bounds: Rect, opacity: f32) -> Result<Self> {
        let context: b::ID2D1DeviceContext = session.raw().cast()?;
        let params = b::D2D1_LAYER_PARAMETERS1 {
            contentBounds: b::D2D_RECT_F {
                left: bounds.left,
                top: bounds.top,
                right: bounds.right,
                bottom: bounds.bottom,
            },
            maskTransform: windows_numerics::Matrix3x2::identity(),
            opacity,
            ..Default::default()
        };
        unsafe { context.PushLayer(&params, None::<&b::ID2D1Layer>) };
        Ok(Self(context))
    }
}

impl Drop for HeaderLayer {
    fn drop(&mut self) {
        unsafe { self.0.PopLayer() };
    }
}

impl FenceChrome {
    #[allow(clippy::too_many_arguments)]
    pub fn draw_group_tile(
        &self,
        session: &DrawingSession<'_>,
        bitmaps: &mut BitmapCache,
        theme: &Theme,
        _scale: f32,
        size: (f32, f32),
        title: &str,
        style: FenceStyle,
        icons: &[GroupTileIcon],
        closed: f32,
        grid_clip_top: f32,
        focused: bool,
        caption_ink: Option<&dyn Fn(Rect) -> Option<bool>>,
    ) -> Result<()> {
        let side = size.0.min(size.1).min(GROUP_TILE_DIP).max(1.0);
        let alpha = group_preview_alpha(closed);
        let state = StateBrushes::new(session, theme)?;
        crate::group_paint::GroupPaint::new(session, theme)?.tile(size.0, size.1, closed, focused);
        if icons.is_empty() {
            let icon = crate::group_icons::GroupIcon::Folder;
            let image = icon.image();
            let bitmap = bitmaps.get_or_upload(session, icon.key(), &image)?;
            let face = compact_face(side);
            let edge = face.width() * 0.42;
            let destination = Rect::from_xywh(
                (side - edge) * 0.5,
                face.top + (face.height() - edge) * 0.5,
                edge,
                edge,
            );
            session.draw_bitmap(&bitmap, &destination, alpha);
        } else {
            // A scrolled-away root icon ends behind the header just as in the real grid.
            let _clip = pecofence_platform::d2d::push_axis_aligned_clip(
                session.raw(),
                0.0,
                grid_clip_top * (1.0 - closed),
                size.0,
                size.1,
            )?;
            for (i, item) in icons.iter().take(GROUP_PREVIEW_COUNT).enumerate() {
                let box_ = icon_box(side, i, item.grid_box, closed);
                draw_item_icon(
                    session,
                    theme,
                    &state,
                    bitmaps,
                    &item.key,
                    item.image.as_deref(),
                    item.failed,
                    false,
                    if item.grid_box.is_some() { 1.0 } else { alpha },
                    1.0,
                    box_.left,
                    box_.top,
                    box_.right - box_.left,
                    5.0,
                )?;
            }
        }
        if alpha <= 0.0 {
            return Ok(());
        }
        let format = self.title_format(style.title_size);
        let room = (side - 12.0).max(1.0);
        let caption = self.fit_width(title, &format, room);
        let width = self
            .title_width(&caption, style.title_size)
            .ceil()
            .min(room);
        let top = compact_face(side).bottom + (side * 0.035).round();
        let label = Rect::from_xywh((side - width) * 0.5, top, width + 0.5, side - top - 3.0);
        let glyphs = self.group_caption_rect(&caption, &format, label);
        let local = caption_ink.and_then(|pick| pick(glyphs)).map(|dark| theme.with_group_caption(dark));
        let theme = local.as_ref().unwrap_or(theme);
        let color = style
            .title_color
            .unwrap_or_else(|| theme.title_ink(theme.text_primary));
        let ink = state.a(with_alpha(color, alpha));
        self.draw_caption(
            session,
            &caption,
            &format,
            &label,
            ink,
            theme
                .text_halo
                .then(|| state.legible.fx(theme, color, alpha, false)),
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_crossfades_monotonically_near_the_compact_size() {
        assert_eq!(group_preview_alpha(0.0), 0.0);
        assert_eq!(group_preview_alpha(0.62), 0.0);
        assert_eq!(group_preview_alpha(1.0), 1.0);
        let values: Vec<_> = (0..=100)
            .map(|i| group_preview_alpha(i as f32 / 100.0))
            .collect();
        assert!(values.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!((group_preview_alpha(0.81) - 0.5).abs() < 0.001);
    }

    #[test]
    fn closed_face_leaves_an_unpainted_caption_slot_and_fits_nine_miniatures() {
        let (x, y, w, h, radius) = group_glass_bounds(96.0, 96.0, 1.0);
        assert_eq!((x, y, w, h), (12.0, 1.0, 72.0, 72.0));
        assert!((radius - w * 0.23).abs() < 0.01);
        for i in 0..9 {
            let icon = icon_box(96.0, i, None, 1.0);
            assert!(icon.left > x && icon.right < x + w && icon.top > y && icon.bottom < y + h);
        }
        assert_eq!(
            group_glass_bounds(560.0, 320.0, 0.0),
            (0.0, 0.0, 560.0, 320.0, 22.0)
        );
    }

    #[test]
    fn each_preview_picture_lands_in_its_actual_cell_and_retraces_its_path() {
        let destinations = [14.0, 89.0, 164.0, 239.0].map(|x| Rect::from_xywh(x, 47.0, 48.0, 48.0));
        for (i, open) in destinations.into_iter().enumerate() {
            let from = icon_box(96.0, i, None, 1.0);
            let at = |t| icon_box(96.0, i, Some(open), t);
            let midpoint = at(0.5);
            assert_eq!((at(1.0).left, at(1.0).top), (from.left, from.top));
            assert_eq!((at(0.0).left, at(0.0).bottom), (open.left, open.bottom));
            assert_eq!(
                (midpoint.left, midpoint.top),
                ((from.left + open.left) * 0.5, (from.top + open.top) * 0.5)
            );
            assert_eq!(midpoint.width(), (from.width() + open.width()) * 0.5);
        }
    }

    #[test]
    fn compact_glass_passes_the_desktop_through_its_face_and_its_caption_slot() -> Result<()> {
        if pecofence_platform::menu_w11::group_contrast_colors().is_some() {
            // Windows contrast mode intentionally uses a stronger accessible plate.
            return Ok(());
        }
        let _ole = pecofence_platform::com::OleGuard::init()?;
        let device = windows_canvas::GpuDevice::new_or_warp()?;
        let surface = device.create_render_target(96, 96)?;
        for theme in [Theme::light(), Theme::dark()] {
            surface.draw(|s| {
                s.clear(ColorF::TRANSPARENT);
                crate::group_paint::GroupPaint::new(s, &theme)?.tile(96.0, 96.0, 1.0, false);
                Ok(())
            })?;
            let pixels = surface.read_pixels()?;
            let alpha_at = |x: usize, y: usize| pixels[(y * 96 + x) * 4 + 3];
            assert_eq!(alpha_at(48, 85), 0, "caption slot");
            assert_eq!(alpha_at(12, 1), 0, "rounded corner");
            assert_eq!(alpha_at(5, 32), 0, "outside the face");
            assert!((5..=36).contains(&alpha_at(48, 34)), "transparent face");
        }
        Ok(())
    }

    #[test]
    fn native_preview_renders_the_first_nine_images_in_reading_order() -> Result<()> {
        let _ole = pecofence_platform::com::OleGuard::init()?;
        let device = windows_canvas::GpuDevice::new_or_warp()?;
        let surface = device.create_render_target(96, 96)?;
        let chrome = FenceChrome::new()?;
        let theme = Theme::light().with_liquid_glass();
        let colors = [
            [211, 33, 92],
            [42, 184, 51],
            [22, 59, 206],
            [240, 142, 43],
            [104, 9, 201],
            [64, 188, 140],
            [156, 205, 221],
            [205, 158, 98],
            [147, 82, 65],
            [230, 197, 115],
        ];
        let mut icons: Vec<_> = colors
            .iter()
            .enumerate()
            .map(|(index, &rgb)| GroupTileIcon {
                key: index.to_string(),
                image: Some(Rc::new(Image::solid(8, 8, rgb))),
                failed: false,
                grid_box: None,
            })
            .collect();
        let mut bitmaps = BitmapCache::new();
        // Both the partial header layer and the resting paint run on a real Direct2D target.
        for alpha in [0.5, 1.0] {
            surface.draw(|session| {
                chrome.draw(
                    session,
                    &mut bitmaps,
                    &theme,
                    1.0,
                    96.0,
                    96.0,
                    Backdrop::Solid,
                    "课程学习",
                    None,
                    None,
                    None,
                    true,
                    1.0,
                    1.0,
                    &[],
                    None,
                    TitleDeco::default(),
                    TitleState {
                        title: 1.0,
                        group_preview: alpha,
                        ..Default::default()
                    },
                    FenceStyle::default(),
                )?;
                chrome.draw_group_tile(
                    session,
                    &mut bitmaps,
                    &theme,
                    1.0,
                    (96.0, 96.0),
                    "课程学习",
                    FenceStyle::default(),
                    &icons,
                    alpha,
                    0.0,
                    false,
                    None,
                )
            })?;
        }
        let pixels = surface.read_pixels()?;
        for (i, [r, g, b]) in colors.into_iter().take(GROUP_PREVIEW_COUNT).enumerate() {
            let slot = icon_box(96.0, i, None, 1.0);
            let x = ((slot.left + slot.right) * 0.5) as usize;
            let y = ((slot.top + slot.bottom) * 0.5) as usize;
            let p = (96 * y + x) * 4;
            assert_eq!(&pixels[p..p + 4], &[b, g, r, 255]);
        }
        assert!(bitmaps.get("9").is_none());
        let midway = device.create_render_target(328, 208)?;
        for (i, item) in icons.iter_mut().take(4).enumerate() {
            item.grid_box = Some(Rect::from_xywh(72.0 + 80.0 * i as f32, 56.0, 48.0, 48.0));
        }
        midway.draw(|s| {
            s.clear(ColorF::TRANSPARENT);
            chrome.draw_group_tile(
                s,
                &mut bitmaps,
                &theme,
                1.0,
                (328.0, 208.0),
                "课程学习",
                FenceStyle::default(),
                &icons,
                0.5,
                36.0,
                false,
                None,
            )
        })?;
        let pixels = midway.read_pixels()?;
        for (i, [r, g, b]) in colors.into_iter().take(4).enumerate() {
            let area = icon_box(96.0, i, icons[i].grid_box, 0.5);
            let x = ((area.left + area.right) * 0.5) as usize;
            let y = ((area.top + area.bottom) * 0.5) as usize;
            let start = 4 * (y * 328 + x);
            assert_eq!(&pixels[start..start + 4], &[b, g, r, 255]);
        }
        let plate = device.create_render_target(328, 208)?;
        plate.draw(|s| {
            s.clear(ColorF::TRANSPARENT);
            crate::group_paint::GroupPaint::new(s, &theme)?.tile(328.0, 208.0, 0.5, false);
            Ok(())
        })?;
        let bare = plate.read_pixels()?;
        let p = 4 * (23 * 328 + 33);
        assert_eq!(
            &pixels[p..p + 4],
            &bare[p..p + 4],
            "the old miniature is gone"
        );
        Ok(())
    }
}
