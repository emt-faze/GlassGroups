//! GlassGroups product profile, first-run routing, and startup integration.
//! Downstream addition for GlassGroups 0.1.

use pecofence_core::geometry::{self, PxRect, WorkArea};
use pecofence_core::rules::{Cond, Rule, RuleSet, Target, TypeCategory};
use pecofence_core::{Config, Fence, FenceKind, ThemeStyle};
use std::path::PathBuf;

pub(crate) fn active() -> bool {
    static ACTIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ACTIVE.get_or_init(|| std::env::var("PECODESK_GROUP_VIEW").as_deref() == Ok("1"))
}

pub(crate) fn profile() -> PathBuf {
    std::env::var_os("GLASSGROUPS_PROFILE")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join("GlassGroups")
        })
}

pub(crate) fn control_title(instance: Option<&str>) -> String {
    if active() {
        format!("GlassGroups.{}", instance.unwrap_or("GlassGroups"))
    } else {
        "PecoFence".into()
    }
}

pub(crate) fn settings_title() -> &'static str {
    if active() {
        "悬停分组 · 设置"
    } else {
        pecofence_core::i18n::text("PecoFence 设置")
    }
}

pub(crate) fn defaults(config: &mut Config) {
    let s = &mut config.settings;
    s.theme_style = ThemeStyle::LiquidGlass;
    s.language = pecofence_core::i18n::Language::SimplifiedChinese;
    s.roll_up.hover_peek = true;
    s.roll_up.hover_open_ms = 1;
    s.roll_up.click_to_expand = false;
    s.roll_up.hover_speed = pecofence_core::HoverSpeed::Fast;
    s.roll_up.compact_rolled = true;
    s.roll_up.push_neighbors = false;
    s.roll_up.hide_inactive_scrollbar = true;
    s.hide_real_icons = true;
    s.keep_icons_hidden = false;
    s.hide_inbox_when_icons_shown = false;
    s.auto_check_updates = false;
    s.usage_stats = false;
    s.autostart = false;
    s.feature_tips = false;
}

const STARTER_NAMES: [&str; 4] = ["课程学习", "创作素材", "常用工具", "待整理"];
const TILE: f32 = pecofence_render::fence_chrome::GROUP_TILE_DIP;

fn starter_axis(room: f32, second: bool, pitch: f32) -> f32 {
    let free = (room - TILE).max(0.0);
    let step = free.min(pitch);
    (free - step) * 0.5 + if second { step } else { 0.0 }
}

/// Only move untouched 0.5.0 starter slots. Read the dimensions saved with each anchor
/// so a disconnected monitor's layout can be upgraded without guessing its current DPI.
pub(crate) fn compact_saved_starters(config: &mut Config) -> bool {
    if config.group_grid_compacted {
        return false;
    }
    for fence in config.layouts.iter_mut().flat_map(|layout| &mut layout.fences) {
        let Some(slot) = STARTER_NAMES.iter().position(|&name| name == fence.title) else { continue };
        let Some(tile) = fence.group_tile_anchor.as_mut() else { continue };
        let open = &mut fence.geometry;
        if fence.locked || fence.tool.is_some() || fence.kind == FenceKind::FolderPortal
            || tile.monitor != open.monitor || tile.work_w != open.work_w || tile.work_h != open.work_h
            || (tile.w - TILE).abs() > 1.0 || (tile.h - TILE).abs() > 1.0
        {
            continue;
        }
        let right = slot % 2 != 0;
        let bottom = slot >= 2;
        let (old_x, old_y) = (starter_axis(tile.work_w, right, 120.0), starter_axis(tile.work_h, bottom, 120.0));
        if (tile.x - old_x).abs() > 0.8 || (tile.y - old_y).abs() > 0.8 {
            continue;
        }
        let panel_at = |origin: f32, size: f32, room: f32| {
            (origin + (TILE - size) * 0.5).clamp(0.0, (room - size).max(0.0))
        };
        if (open.x - panel_at(tile.x, open.w, tile.work_w)).abs() > 1.0
            || (open.y - panel_at(tile.y, open.h, tile.work_h)).abs() > 1.0
        {
            continue;
        }
        tile.x = starter_axis(tile.work_w, right, TILE);
        tile.y = starter_axis(tile.work_h, bottom, TILE);
        open.x = panel_at(tile.x, open.w, tile.work_w);
        open.y = panel_at(tile.y, open.h, tile.work_h);
    }
    config.group_grid_compacted = true;
    true
}

/// Keep the chosen tile center even when a new panel would extend beyond a monitor edge.
pub(crate) fn new_tile_anchor(panel: PxRect, work: &WorkArea) -> pecofence_core::NormGeometry {
    let side = ((TILE * work.scale()).round() as i32)
        .min(panel.width()).min(work.right - work.left).min(work.bottom - work.top).max(1);
    let left = (panel.left + (panel.width() - side).div_euclid(2)).clamp(work.left, work.right - side);
    let top = (panel.top + (panel.height() - side).div_euclid(2)).clamp(work.top, work.bottom - side);
    geometry::normalize(PxRect { left, top, right: left + side, bottom: top + side }, work)
}

pub(crate) fn first_groups(work: &WorkArea, config: &mut Config) -> Vec<Fence> {
    let w = work.width_dip().max(1.0);
    let h = work.height_dip().max(1.0);
    let tile_w = w.min(TILE);
    let tile_h = h.min(TILE);
    let expanded_w = w.min(560.0);
    let expanded_h = h.min(320.0);
    let to_px = |v: f32| (v * work.scale()).round() as i32;
    let rectangle = |x, y, width, height| PxRect {
        left: work.left + to_px(x),
        top: work.top + to_px(y),
        right: work.left + to_px(x + width),
        bottom: work.top + to_px(y + height),
    };
    let mut fences = Vec::with_capacity(STARTER_NAMES.len());
    for (i, name) in STARTER_NAMES.iter().enumerate() {
        let x = starter_axis(w, i % 2 != 0, TILE);
        let y = starter_axis(h, i >= 2, TILE);
        let tile = rectangle(x, y, tile_w, tile_h);
        let open_x = (x + (tile_w - expanded_w) * 0.5).clamp(0.0, w - expanded_w);
        let open_y = (y + (tile_h - expanded_h) * 0.5).clamp(0.0, h - expanded_h);
        let rect = rectangle(open_x, open_y, expanded_w, expanded_h);
        let inbox = i == 3;
        let mut f = Fence::new(
            name,
            if inbox {
                FenceKind::Inbox
            } else {
                FenceKind::Virtual
            },
            geometry::normalize(rect, work),
        );
        f.view.icon_size = config.settings.icon_size;
        f.view.auto_height = false;
        f.open_folders_inside = true;
        f.rolled_up = true;
        f.group_tile_anchor = Some(geometry::normalize(tile, work));
        f.expanded_h = expanded_h;
        f.hide_when_empty = inbox;
        fences.push(f);
    }
    use TypeCategory::{Documents, Folders, Images, Music, Programs, Shortcuts, Video};
    let assign = |group: usize, title: &str, types| {
        Rule::new(
            title,
            Target::Fence(fences[group].id),
            vec![Cond::Type(types)],
        )
    };
    config.rules = RuleSet {
        list: vec![
            assign(2, "程序与快捷方式", vec![Programs, Shortcuts]),
            assign(1, "图片、音频与视频", vec![Images, Music, Video]),
            assign(0, "文件夹与文档", vec![Folders, Documents]),
        ],
        ..RuleSet::default()
    };
    fences
}

pub(crate) fn set_startup(on: bool, portable: bool) -> windows_core::Result<()> {
    if !on {
        return pecofence_platform::autostart::set_command("GlassGroups", None);
    }
    let launcher = std::env::current_exe()
        .map_err(|_| windows_core::Error::from_thread())?
        .parent()
        .and_then(|e| e.parent())
        .map(|p| p.join("GlassGroups.exe"));
    let launcher = launcher.filter(|p| p.is_file()).ok_or_else(|| {
        windows_core::Error::new(
            windows_core::HRESULT(0x80070002u32 as i32),
            "GlassGroups.exe missing",
        )
    })?;
    let mode = if portable { " --portable" } else { "" };
    let command = format!("\"{}\"{mode}", launcher.display());
    pecofence_platform::autostart::set_command("GlassGroups", Some(&command))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_groups_center_the_closed_tiles_on_a_scaled_laptop() {
        let work = WorkArea {
            device_path: "monitor".into(),
            gdi_name: "display".into(),
            left: -1280,
            right: 0,
            top: 0,
            bottom: 720,
            dpi: 144,
            mon_left: -1280,
            mon_right: 0,
            mon_top: 0,
            mon_bottom: 768,
        };
        let groups = first_groups(&work, &mut Config::default());
        let tiles: Vec<_> = groups
            .iter()
            .map(|f| geometry::denormalize(f.group_tile_anchor.as_ref().unwrap(), &work))
            .collect();
        assert_eq!((tiles[0].width(), tiles[0].height()), (144, 144));
        assert_eq!(tiles[0].left - work.left, work.right - tiles[3].right);
        assert_eq!(tiles[0].top - work.top, work.bottom - tiles[3].bottom);
        assert_eq!(tiles[0].right, tiles[1].left);
        assert_eq!(tiles[0].bottom, tiles[2].top);
        for (group, tile) in groups.iter().zip(tiles) {
            let open = geometry::denormalize(&group.geometry, &work);
            assert_eq!(open.center(), tile.center());
        }
    }
}
