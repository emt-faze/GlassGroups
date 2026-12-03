pub type Rgba = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub dark: bool,
    pub high_contrast: bool,
    pub accent: Rgba,
    pub foreground: Rgba,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Fill {
        rect: [f32; 4],
        radius: f32,
        ink: Rgba,
    },
    Stroke {
        rect: [f32; 4],
        radius: f32,
        width: f32,
        ink: Rgba,
    },
    Line {
        from: [f32; 2],
        to: [f32; 2],
        width: f32,
        ink: Rgba,
    },
    Gradient {
        rect: [f32; 4],
        radius: f32,
        from: Rgba,
        to: Rgba,
        start: [f32; 2],
        end: [f32; 2],
    },
}

/// Renders the closed-or-transitioning desktop group tile with a barely perceptible cool wash
/// over the live DirectComposition desktop backdrop.
pub fn tile(w: f32, h: f32, closed: f32, focused: bool, style: Style, mut emit: impl FnMut(Shape)) {
    let Some(rect) = valid_rect([0.0, 0.0, w, h]) else {
        return;
    };
    let c = closed.clamp(0.0, 1.0);
    let radius = surface_radius(rect);

    if style.high_contrast {
        emit_high_contrast_surface(rect, radius, 1.0, style, &mut emit);
        if focused {
            emit_high_contrast_focus(rect, radius, style, &mut emit);
        }
        return;
    }

    let base_alpha = if style.dark {
        lerp(0.075, 0.085, c)
    } else {
        lerp(0.060, 0.072, c)
    };
    emit_clear_glass_surface(rect, radius, base_alpha, 1.0, style, &mut emit);

    if focused {
        emit_fluid_focus(rect, radius, false, 0.19, style, &mut emit);
    }
}

/// Renders the expanded borderless fluid panel with minimal diffuse wash (5-10%) so the real
/// desktop stays clearly visible through the center.
pub fn panel(w: f32, h: f32, openness: f32, style: Style, mut emit: impl FnMut(Shape)) {
    let Some(rect) = valid_rect([0.0, 0.0, w, h]) else {
        return;
    };
    let open = openness.clamp(0.0, 1.0);
    if open <= 0.001 {
        return;
    }
    let alpha_scale = open * open * (3.0 - 2.0 * open);
    let radius = surface_radius(rect);

    if style.high_contrast {
        emit_high_contrast_surface(rect, radius, alpha_scale, style, &mut emit);
        return;
    }

    let base_alpha = if style.dark { 0.085 } else { 0.065 };
    emit_clear_glass_surface(rect, radius, base_alpha, alpha_scale, style, &mut emit);
}

/// Renders an interactive 44DIP folder list row with borderless rounded neutral selection/focus.
pub fn row(
    rect: [f32; 4],
    hovered: bool,
    selected: bool,
    focused: bool,
    style: Style,
    mut emit: impl FnMut(Shape),
) {
    let Some(rect) = valid_rect(rect) else {
        return;
    };
    let radius = clamp_radius(rect, 10.0);

    if style.high_contrast {
        emit_high_contrast_row(rect, radius, hovered, selected, focused, style, &mut emit);
        return;
    }

    if selected {
        let base_neutral = if style.dark {
            [0.86, 0.90, 0.98, 1.0]
        } else {
            [0.10, 0.14, 0.22, 1.0]
        };
        let tinted = mix_rgba(base_neutral, style.accent, 0.22);
        let tl_alpha: f32 = if style.dark {
            if hovered { 0.30 } else { 0.25 }
        } else if hovered {
            0.26
        } else {
            0.21
        };
        let br_alpha = (tl_alpha - 0.05).max(0.12);
        emit(Shape::Gradient {
            rect,
            radius,
            from: with_alpha(tinted, tl_alpha),
            to: with_alpha(tinted, br_alpha),
            start: [rect[0], rect[1]],
            end: [rect[0] + rect[2], rect[1] + rect[3]],
        });
    } else if hovered {
        let (from_ink, to_ink) = if style.dark {
            ([1.0, 1.0, 1.0, 0.16], [0.90, 0.94, 1.0, 0.09])
        } else {
            ([1.0, 1.0, 1.0, 0.24], [0.92, 0.95, 1.0, 0.14])
        };
        emit(Shape::Gradient {
            rect,
            radius,
            from: from_ink,
            to: to_ink,
            start: [rect[0], rect[1]],
            end: [rect[0] + rect[2], rect[1] + rect[3]],
        });
    }

    if focused {
        emit_fluid_focus(rect, radius, selected, 0.24, style, &mut emit);
    }
}

/// Renders a compact, rounded, borderless breadcrumb segment with clear neutral current/hover wash.
pub fn breadcrumb(
    rect: [f32; 4],
    current: bool,
    hovered: bool,
    style: Style,
    mut emit: impl FnMut(Shape),
) {
    let Some(rect) = valid_rect(rect) else {
        return;
    };
    if !current && !hovered {
        return;
    }

    let radius = clamp_radius(rect, (rect[3] * 0.42).min(10.0));

    if style.high_contrast {
        let fill_alpha = if current { 0.18 } else { 0.10 };
        emit(Shape::Fill {
            rect,
            radius,
            ink: with_alpha(style.foreground, fill_alpha),
        });
        if let Some(inner) = inset_rect(rect, 0.5) {
            emit(Shape::Stroke {
                rect: inner,
                radius: clamp_radius(inner, (radius - 0.5).max(0.0)),
                width: if current { 1.5 } else { 1.0 },
                ink: with_alpha(style.foreground, if current { 0.90 } else { 0.68 }),
            });
        }
        return;
    }

    let (from_ink, to_ink) = if current {
        if style.dark {
            (
                [1.0, 1.0, 1.0, if hovered { 0.24 } else { 0.20 }],
                [0.88, 0.93, 1.0, if hovered { 0.17 } else { 0.13 }],
            )
        } else {
            (
                [1.0, 1.0, 1.0, if hovered { 0.32 } else { 0.26 }],
                [0.92, 0.95, 1.0, if hovered { 0.22 } else { 0.18 }],
            )
        }
    } else if style.dark {
        ([1.0, 1.0, 1.0, 0.12], [0.88, 0.93, 1.0, 0.07])
    } else {
        ([1.0, 1.0, 1.0, 0.18], [0.92, 0.95, 1.0, 0.10])
    };

    emit(Shape::Gradient {
        rect,
        radius,
        from: from_ink,
        to: to_ink,
        start: [rect[0], rect[1]],
        end: [rect[0] + rect[2], rect[1] + rect[3]],
    });
}

fn emit_clear_glass_surface(
    rect: [f32; 4],
    radius: f32,
    diffuse_alpha: f32,
    alpha_scale: f32,
    style: Style,
    emit: &mut impl FnMut(Shape),
) {
    let [x, y, w, h] = rect;
    let diffuse = diffuse_alpha.clamp(0.05, 0.10);

    // Subtle 5-10% cool-neutral optical wash that leaves the desktop wallpaper clearly visible.
    let (wash_tl, wash_br) = if style.dark {
        (
            [0.08, 0.10, 0.15, (diffuse - 0.012).max(0.05) * alpha_scale],
            [0.05, 0.07, 0.11, (diffuse + 0.012).min(0.10) * alpha_scale],
        )
    } else {
        (
            [0.97, 0.985, 1.0, (diffuse - 0.010).max(0.05) * alpha_scale],
            [
                0.92,
                0.955,
                0.995,
                (diffuse + 0.012).min(0.10) * alpha_scale,
            ],
        )
    };
    emit(Shape::Gradient {
        rect,
        radius,
        from: wash_tl,
        to: wash_br,
        start: [x, y],
        end: [x + w, y + h],
    });

    // Whisper-quiet 1-3% diagonal corner lights preserve pure glass translucency.
    let tl_light = (if style.dark { 0.022 } else { 0.028 }) * alpha_scale;
    emit(Shape::Gradient {
        rect,
        radius,
        from: [1.0, 1.0, 1.0, tl_light],
        to: [1.0, 1.0, 1.0, 0.0],
        start: [x, y],
        end: [x + w, y + h],
    });

    let br_light = (if style.dark { 0.014 } else { 0.018 }) * alpha_scale;
    emit(Shape::Gradient {
        rect,
        radius,
        from: [0.92, 0.96, 1.0, br_light],
        to: [0.92, 0.96, 1.0, 0.0],
        start: [x + w, y + h],
        end: [x, y],
    });
}

fn emit_fluid_focus(
    rect: [f32; 4],
    radius: f32,
    boosted: bool,
    base_alpha: f32,
    style: Style,
    emit: &mut impl FnMut(Shape),
) {
    let neutral = if style.dark {
        [0.90, 0.94, 1.0, 1.0]
    } else {
        [0.14, 0.18, 0.26, 1.0]
    };
    let focus_rgb = mix_rgba(neutral, style.accent, 0.28);
    let alpha = if boosted {
        (base_alpha + 0.08).min(0.38)
    } else {
        base_alpha
    };
    emit(Shape::Fill {
        rect,
        radius,
        ink: with_alpha(focus_rgb, alpha),
    });
}

fn emit_high_contrast_surface(
    rect: [f32; 4],
    radius: f32,
    alpha_scale: f32,
    style: Style,
    emit: &mut impl FnMut(Shape),
) {
    let bg = if style.dark {
        [0.05, 0.06, 0.08, 0.96]
    } else {
        [0.98, 0.98, 0.99, 0.96]
    };
    emit(Shape::Fill {
        rect,
        radius,
        ink: scale_alpha(bg, alpha_scale),
    });
    if let Some(border_rect) = inset_rect(rect, 1.0) {
        emit(Shape::Stroke {
            rect: border_rect,
            radius: clamp_radius(border_rect, (radius - 1.0).max(0.0)),
            width: 2.0,
            ink: scale_alpha(with_alpha(style.foreground, 0.92), alpha_scale),
        });
    }
}

fn emit_high_contrast_row(
    rect: [f32; 4],
    radius: f32,
    hovered: bool,
    selected: bool,
    focused: bool,
    style: Style,
    emit: &mut impl FnMut(Shape),
) {
    if selected {
        emit(Shape::Fill {
            rect,
            radius,
            ink: with_alpha(mix_rgba(style.foreground, style.accent, 0.5), 0.30),
        });
        if let Some(inner) = inset_rect(rect, 0.5) {
            emit(Shape::Stroke {
                rect: inner,
                radius: clamp_radius(inner, (radius - 0.5).max(0.0)),
                width: 1.5,
                ink: with_alpha(style.foreground, 0.88),
            });
        }
        let bar_h = (rect[3] * 0.44).max(6.0).min(rect[3] - 6.0);
        if rect[2] > 14.0 && bar_h > 2.0 {
            emit(Shape::Fill {
                rect: [rect[0] + 4.0, rect[1] + (rect[3] - bar_h) * 0.5, 3.0, bar_h],
                radius: 1.5,
                ink: with_alpha(style.foreground, 0.96),
            });
        }
    } else if hovered {
        emit(Shape::Fill {
            rect,
            radius,
            ink: with_alpha(style.foreground, 0.14),
        });
        if let Some(inner) = inset_rect(rect, 0.5) {
            emit(Shape::Stroke {
                rect: inner,
                radius: clamp_radius(inner, (radius - 0.5).max(0.0)),
                width: 1.25,
                ink: with_alpha(style.foreground, 0.72),
            });
        }
    }

    if focused {
        if let Some(focus_rect) = inset_rect(rect, 0.5) {
            emit_high_contrast_focus(
                focus_rect,
                clamp_radius(focus_rect, (radius - 0.5).max(0.0)),
                style,
                emit,
            );
        }
    }
}

fn emit_high_contrast_focus(
    rect: [f32; 4],
    radius: f32,
    style: Style,
    emit: &mut impl FnMut(Shape),
) {
    emit(Shape::Stroke {
        rect,
        radius,
        width: 2.0,
        ink: with_alpha(style.foreground, 0.96),
    });
}

fn valid_rect(rect: [f32; 4]) -> Option<[f32; 4]> {
    if rect[2].is_finite()
        && rect[3].is_finite()
        && rect[0].is_finite()
        && rect[1].is_finite()
        && rect[2] > 0.0
        && rect[3] > 0.0
    {
        Some(rect)
    } else {
        None
    }
}

fn inset_rect(rect: [f32; 4], pad: f32) -> Option<[f32; 4]> {
    valid_rect([
        rect[0] + pad,
        rect[1] + pad,
        rect[2] - 2.0 * pad,
        rect[3] - 2.0 * pad,
    ])
}

fn clamp_radius(rect: [f32; 4], r: f32) -> f32 {
    r.clamp(0.0, 0.5 * rect[2].min(rect[3]))
}

pub(crate) fn surface_radius(rect: [f32; 4]) -> f32 {
    let min_dim = rect[2].min(rect[3]);
    clamp_radius(rect, (min_dim * 0.23).clamp(8.0, 22.0))
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    [
        lerp(a[0], b[0], t).clamp(0.0, 1.0),
        lerp(a[1], b[1], t).clamp(0.0, 1.0),
        lerp(a[2], b[2], t).clamp(0.0, 1.0),
        lerp(a[3], b[3], t).clamp(0.0, 1.0),
    ]
}

fn with_alpha(c: Rgba, alpha: f32) -> Rgba {
    [
        c[0].clamp(0.0, 1.0),
        c[1].clamp(0.0, 1.0),
        c[2].clamp(0.0, 1.0),
        alpha.clamp(0.0, 1.0),
    ]
}

fn scale_alpha(c: Rgba, factor: f32) -> Rgba {
    with_alpha(c, c[3] * factor.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_surfaces_stay_borderless_through_motion_and_selection() {
        for dark in [false, true] {
            let style = Style {
                dark,
                high_contrast: false,
                accent: [0.3, 0.6, 0.9, 1.0],
                foreground: if dark { [1.0; 4] } else { [0.1, 0.1, 0.1, 1.0] },
            };
            let surface = |expected| {
                move |shape| match shape {
                    Shape::Fill { rect, .. } | Shape::Gradient { rect, .. } => {
                        assert_eq!(rect, expected)
                    }
                    _ => panic!("normal materials must not draw a contour"),
                }
            };
            let bounds = [0.0, 0.0, 96.0, 96.0];
            for phase in [0.0, 0.25, 0.5, 0.75, 1.0] {
                tile(96.0, 96.0, phase, true, style, surface(bounds));
                panel(96.0, 96.0, phase, style, surface(bounds));
            }
            let rect = [12.0, 48.0, 280.0, 40.0];
            for hover in [false, true] {
                for selected in [false, true] {
                    for focus in [false, true] {
                        row(rect, hover, selected, focus, style, surface(rect));
                    }
                    breadcrumb(rect, selected, hover, style, surface(rect));
                }
            }
        }
    }
}
