use super::*;
use model::{HEADER, ROW};
use pecofence_render::{RoundedRect, text};

impl FenceViewState {
    pub(in crate::fence_window) fn draw_folder_browser(&mut self) -> Result<()> {
        self.group_label_frame(false);
        let layout = self.browser_layout();
        let visible = layout.visible_rows();
        let b = &mut self.folder_browser;
        b.first = b.first.min(self.items.len().saturating_sub(visible));
        // Include the partially visible bottom row. Only request Shell pictures for rows in view.
        let band = b.first..(b.first + visible + 1).min(self.items.len());
        let label_w = (layout.width - 84.0).max(1.0);
        self.ensure_icons_and_labels(label_w, label_w, [band.clone(), 0..0], |_| true);
        let b = &self.folder_browser;
        let theme = self
            .material_foreground()
            .with_label_color(self.behavior.label_color.get());
        let fmt = self.chrome.row_format();
        let strong = self.chrome.group_format();
        let depth = b.parents.len();
        let cur_name = b
            .current
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy());
        let icons = self.icons.borrow();
        let mut bitmaps = self.bitmaps.borrow_mut();
        let ok = self.content_panel.draw(self.dpi, |s, w, h| {
            s.clear(ColorF::TRANSPARENT);
            let paint = pecofence_render::group_paint::GroupPaint::new(s, &theme)?;
            let ink = s.create_solid_brush(paint.foreground())?;
            let quiet = s.create_solid_brush(paint.secondary(theme.text_secondary))?;
            let caption_ink = s.create_solid_brush(ColorF::TRANSPARENT)?;
            let halo = s.create_solid_brush(ColorF::TRANSPARENT)?;
            let draw_name = |key, text: &str, format: &pecofence_render::TextFormat, rect: Rect, fallback: &_| {
                let glyphs = self.chrome.group_caption_rect(text, format, rect);
                if let Some(dark) = self.group_caption_dark(key, glyphs) {
                    self.chrome.draw_group_name(s, text, format, rect, dark, &caption_ink, &halo);
                } else {
                    s.draw_text(text, format, &rect, fallback);
                }
            };
            let chevron =
                |x, y, back| paint.chevron(x, y, back, paint.secondary(theme.text_secondary));
            paint.breadcrumb(
                Rect::new(9.0, 5.0, 41.0, HEADER - 7.0),
                false,
                b.hover == Some(Hit::Back),
            );
            chevron(26.0, HEADER / 2.0 - 1.0, true);
            let crumbs = layout.crumbs(&b.crumb_widths);
            for (slot, &(level, left, right)) in crumbs.iter().enumerate() {
                let label = if level == depth {
                    cur_name.as_deref().unwrap_or(&self.title)
                } else {
                    &b.parents[level].name
                };
                let rect = Rect::new(left + 7.0, 0.0, right - 12.0, HEADER);
                let shown = if slot > 0 && crumbs[slot - 1].0 + 1 < level {
                    format!("… {}", label)
                } else {
                    label.to_owned()
                };
                let format = if level == depth { strong } else { &fmt };
                paint.breadcrumb(
                    Rect::new(left, 6.0, right - 7.0, HEADER - 6.0),
                    level == depth,
                    b.hover == Some(Hit::Crumb(level)),
                );
                draw_name(super::super::caption::Label::Crumb(level),
                    &text::fit_width(&shown, format, rect.width().max(1.0)),
                    format,
                    rect,
                    if level == depth { &ink } else { &quiet },
                );
                if level < depth {
                    chevron(right - 10.0, HEADER / 2.0, false);
                }
            }
            if band.is_empty() {
                let empty = self.empty_override.unwrap_or_else(|| {
                    pecofence_core::i18n::text(if self.portal_missing {
                        "找不到此文件夹。"
                    } else {
                        "此文件夹为空。"
                    })
                });
                let r = Rect::new(14.0, HEADER + 4.0, w - 14.0, HEADER + ROW + 4.0);
                draw_name(super::super::caption::Label::Empty,
                    &text::fit_width(empty, &fmt, r.width().max(1.0)),
                    &fmt,
                    r,
                    &quiet,
                );
            }
            for i in band.clone() {
                let item = &self.items[i];
                let y = HEADER + (i - b.first) as f32 * ROW;
                let chosen = self.selected.contains(&i) || self.drop_item == Some(i);
                let r = Rect::new(9.0, y + 2.0, w - 10.0, y + ROW - 2.0);
                paint.row(
                    r,
                    b.hover == Some(Hit::Item(i)),
                    chosen,
                    self.focus_visible && self.anchor_index == Some(i),
                );
                let x = 16.0;
                if let Some(img) = &item.icon {
                    let key = item.draw_key(&icons);
                    let bitmap = bitmaps.get_or_upload(s, &key, img)?;
                    s.draw_bitmap(
                        &bitmap,
                        &Rect::from_xywh(x, y + (ROW - 32.0) / 2.0, 32.0, 32.0),
                        1.0,
                    );
                } else {
                    s.draw_rounded_rect(
                        &RoundedRect::uniform(Rect::from_xywh(x + 2.0, y + 9.0, 12.0, 16.0), 1.5),
                        &quiet,
                        1.4,
                    );
                }
                let r = Rect::new(56.0, y, w - 35.0, y + ROW);
                draw_name(super::super::caption::Label::Item(item.id),
                    &text::fit_width(&item.name, &fmt, r.width().max(1.0)),
                    &fmt,
                    r,
                    &ink,
                );
                if item.is_folder {
                    chevron(w - 25.0, y + ROW / 2.0, false);
                }
            }
            let len = self.items.len();
            if len > visible {
                let track = (h - HEADER - 8.0).max(1.0);
                let thumb = (visible as f32 / len as f32 * track).max(10.0).min(track);
                let top = HEADER + 4.0 + b.first as f32 / (len - visible) as f32 * (track - thumb);
                s.fill_rounded_rect(
                    &RoundedRect::uniform(Rect::from_xywh(w - 4.5, top, 2.0, thumb), 1.0),
                    &quiet,
                );
            }
            Ok(())
        })?;
        drop(bitmaps);
        drop(icons);
        drop(fmt);
        self.note_draw_result(ok);
        self.content_busy = false;
        Ok(())
    }
}
