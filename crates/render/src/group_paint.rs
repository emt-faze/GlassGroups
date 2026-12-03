//! Direct2D adapter for the palette and shapes of the native group interface.
use crate::Theme;
use crate::group_visuals::{self, Rgba, Shape, Style};
use windows_canvas::{Brush, ColorF, DrawingSession, GradientStop, Rect, RoundedRect, Vector2};
use windows_core::Result;
use windows_numerics::Matrix3x2;

pub struct GroupPaint<'a, 'device> {
    session: &'a DrawingSession<'device>,
    brush: Brush,
    style: Style,
}

fn rgba(c: ColorF) -> Rgba {
    [c.r, c.g, c.b, c.a]
}
fn rgbref(c: u32) -> Rgba {
    [
        (c & 255) as f32 / 255.0,
        ((c >> 8) & 255) as f32 / 255.0,
        ((c >> 16) & 255) as f32 / 255.0,
        1.0,
    ]
}
fn bounds(r: Rect) -> [f32; 4] {
    [r.left, r.top, r.width(), r.height()]
}
fn rounded(r: [f32; 4], radius: f32) -> RoundedRect {
    RoundedRect::uniform(Rect::from_xywh(r[0], r[1], r[2], r[3]), radius)
}
fn color([r, g, b, a]: Rgba) -> ColorF {
    ColorF::new(r, g, b, a)
}

impl<'a, 'device> GroupPaint<'a, 'device> {
    pub fn new(session: &'a DrawingSession<'device>, theme: &Theme) -> Result<Self> {
        let system = pecofence_platform::menu_w11::group_contrast_colors();
        let (foreground, accent) = system.map_or(
            (rgba(theme.text_primary), rgba(theme.accent)),
            |(fg, sel)| (rgbref(fg), rgbref(sel)),
        );
        let style = Style {
            dark: foreground[0] * 0.213 + foreground[1] * 0.715 + foreground[2] * 0.072 > 0.55,
            high_contrast: system.is_some(),
            accent,
            foreground,
        };
        Ok(Self {
            session,
            brush: session.create_solid_brush(ColorF::TRANSPARENT)?,
            style,
        })
    }

    pub fn foreground(&self) -> ColorF {
        color(self.style.foreground)
    }
    pub fn secondary(&self, normal: ColorF) -> ColorF {
        if self.style.high_contrast {
            self.foreground()
        } else {
            normal
        }
    }
    fn on_face(&self, w: f32, h: f32, closed: f32, draw: impl FnOnce(f32, f32)) {
        let (x, y, width, height, _) = crate::fence_chrome::group_glass_bounds(w, h, closed);
        let previous = self.session.transform();
        self.session
            .set_transform(&(Matrix3x2::translation(x, y) * previous));
        draw(width, height);
        self.session.set_transform(&previous);
    }
    pub fn tile(&self, w: f32, h: f32, closed: f32, focus: bool) {
        let alpha = crate::fence_chrome::group_preview_alpha(closed);
        if alpha > 0.0 {
            self.on_face(w, h, closed, |width, height| {
                group_visuals::tile(width, height, closed, focus, self.style, |s| {
                    self.draw(s, alpha)
                });
            });
        }
    }
    pub fn panel(&self, w: f32, h: f32, closed: f32, openness: f32) {
        self.on_face(w, h, closed, |width, height| {
            group_visuals::panel(width, height, openness, self.style, |s| self.draw(s, 1.0));
        });
    }
    pub fn row(&self, r: Rect, hover: bool, selected: bool, focus: bool) {
        group_visuals::row(bounds(r), hover, selected, focus, self.style, |s| {
            self.draw(s, 1.0)
        });
    }
    pub fn breadcrumb(&self, r: Rect, current: bool, hover: bool) {
        group_visuals::breadcrumb(bounds(r), current, hover, self.style, |s| self.draw(s, 1.0));
    }
    pub fn chevron(&self, x: f32, y: f32, back: bool, ink: ColorF) {
        let tip = [x + if back { -4.0 } else { 3.0 }, y];
        for (from, to) in [([x, y - 4.0], tip), (tip, [x, y + 4.0])] {
            self.draw(
                Shape::Line {
                    from,
                    to,
                    width: 1.5,
                    ink: rgba(ink),
                },
                1.0,
            );
        }
    }
    fn draw(&self, shape: Shape, opacity: f32) {
        let ink_color = |rgba: Rgba| {
            let mut ink = color(rgba);
            ink.a *= opacity;
            ink
        };
        match shape {
            Shape::Fill { rect, radius, ink } => {
                self.brush.set_color(ink_color(ink));
                self.session
                    .fill_rounded_rect(&rounded(rect, radius), &self.brush);
            }
            Shape::Gradient {
                rect,
                radius,
                from,
                to,
                start,
                end,
            } => {
                let gradient = self.session.create_linear_gradient(
                    Vector2::new(start[0], start[1]),
                    Vector2::new(end[0], end[1]),
                    &[
                        GradientStop::new(0.0, ink_color(from)),
                        GradientStop::new(1.0, ink_color(to)),
                    ],
                );
                if let Ok(brush) = gradient {
                    self.session
                        .fill_rounded_rect(&rounded(rect, radius), &brush);
                } else {
                    self.brush.set_color(ink_color(from));
                    self.session
                        .fill_rounded_rect(&rounded(rect, radius), &self.brush);
                }
            }
            Shape::Stroke {
                rect,
                radius,
                width,
                ink,
            } => {
                self.brush.set_color(ink_color(ink));
                self.session
                    .draw_rounded_rect(&rounded(rect, radius), &self.brush, width);
            }
            Shape::Line {
                from,
                to,
                width,
                ink,
            } => {
                self.brush.set_color(ink_color(ink));
                self.session.draw_line(
                    Vector2::new(from[0], from[1]),
                    Vector2::new(to[0], to[1]),
                    &self.brush,
                    width,
                );
            }
        }
    }
}
