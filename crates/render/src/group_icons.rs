//! Original GlassGroups artwork shared by the native grid, miniature, and directory list.
use crate::backdrop::Image;
use std::{path::Path, rc::Rc};

const EDGE: usize = 128;
const BYTES: usize = EDGE * EDGE * 4;
const ICONS: &[u8; 7 * BYTES] = include_bytes!("../../../glassgroups/artwork/icons.bgra");

/// Keep an application's own pixels. Solid square icons cover the face; glyphs with transparent
/// margins sit on a quiet complementary surface so they remain identifiable in the 3x3 miniature.
/// This runs once on the Shell worker before caching for all three views.
pub fn rounded_shell_icon(image: &Image) -> Image {
    if image.width == 0 || image.height == 0 {
        return image.clone();
    }
    let side = image.width.max(image.height);
    let edge = side as f32;
    let mut sum = [0u32; 4];
    let mut covered = 0;
    for y in 0..5 {
        for x in 0..5 {
            let sx = ((x as f32 + 0.5) * image.width as f32 / 5.0) - 0.5;
            let sy = ((y as f32 + 0.5) * image.height as f32 / 5.0) - 0.5;
            let px = image.sample(sx, sy);
            covered += usize::from(px[3] >= 245);
            for channel in 0..4 {
                sum[channel] += u32::from(px[channel]);
            }
        }
    }
    let has_face = image.width == image.height && covered >= 23;
    let mean = [0, 1, 2].map(|c| sum[c] as f32 * 255.0 / sum[3].max(1) as f32);
    let luma = mean[0] * 0.072 + mean[1] * 0.715 + mean[2] * 0.213;
    let light = luma < 150.0;
    let ink = mean.map(|c| {
        if light {
            220.0 + c * 0.08
        } else {
            36.0 + c * 0.14
        }
    });
    let ratio = if has_face { 1.0 } else { 0.83 };
    let w = image.width as f32 * ratio;
    let h = image.height as f32 * ratio;
    let (left, top) = ((edge - w) * 0.5, (edge - h) * 0.5);
    let radius = edge * 0.235;
    let mut bgra = Vec::with_capacity(side as usize * side as usize * 4);
    for y in 0..side {
        let fy = y as f32 + 0.5;
        let dy = (radius - fy).max(fy - (edge - radius)).max(0.0);
        for x in 0..side {
            let fx = x as f32 + 0.5;
            let dx = (radius - fx).max(fx - (edge - radius)).max(0.0);
            let coverage = (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            let px = if (left..left + w).contains(&fx) && (top..top + h).contains(&fy) {
                image.sample((fx - left) / ratio - 0.5, (fy - top) / ratio - 0.5)
            } else {
                [0; 4]
            };
            let uncovered = 1.0 - f32::from(px[3]) / 255.0;
            for c in 0..3 {
                let value = f32::from(px[c]) + uncovered * ink[c];
                bgra.push((value * coverage + 0.5).min(255.0) as u8);
            }
            bgra.push((255.0 * coverage + 0.5) as u8);
        }
    }
    Image {
        width: side,
        height: side,
        bgra,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub enum GroupIcon {
    Folder,
    Document,
    Image,
    Audio,
    Video,
    Archive,
    Group,
}

impl GroupIcon {
    pub fn for_path(path: &Path, folder: bool) -> Option<Self> {
        if folder {
            return Some(Self::Folder);
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())?
            .to_ascii_lowercase();
        match ext.as_str() {
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "tif" | "tiff" | "svg" | "heic"
            | "avif" => Some(Self::Image),
            "mp3" | "wav" | "m4a" | "flac" | "aac" | "opus" | "ogg" | "aiff" => Some(Self::Audio),
            "mp4" | "mov" | "mkv" | "avi" | "webm" | "wmv" | "m4v" => Some(Self::Video),
            "zip" | "7z" | "rar" | "gz" | "tar" | "bz2" | "xz" => Some(Self::Archive),
            "txt" | "md" | "pdf" | "rtf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx"
            | "odt" | "ods" | "csv" | "epub" => Some(Self::Document),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        [
            "gg04/folder",
            "gg04/document",
            "gg04/image",
            "gg04/audio",
            "gg04/video",
            "gg04/archive",
            "gg04/group",
        ][self as usize]
    }

    /// Resize the tray mark from premultiplied artwork without introducing a colour fringe.
    pub fn tray_mark(size: u32) -> Vec<u8> {
        let image = Self::Group.image();
        let size = size.max(1);
        let small = image.downscale_box((image.width / size).max(1));
        if small.width == size {
            return small.bgra;
        }
        let step = small.width as f32 / size as f32;
        (0..size)
            .flat_map(|y| {
                (0..size).flat_map({
                    let image = &small;
                    move |x| {
                        image.sample((x as f32 + 0.5) * step - 0.5, (y as f32 + 0.5) * step - 0.5)
                    }
                })
            })
            .collect()
    }

    pub fn image(self) -> Rc<Image> {
        thread_local! {
            static IMAGES: [Rc<Image>; 7] = std::array::from_fn(|i| Rc::new(Image {
                width: EDGE as u32,
                height: EDGE as u32,
                bgra: ICONS[i * BYTES..(i + 1) * BYTES].to_vec(),
            }));
        }
        IMAGES.with(|images| Rc::clone(&images[self as usize]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_icons_keep_their_colors_and_rounded_premultiplied_corners() {
        let solid = Image::solid(64, 64, [245, 72, 48]);
        let tile = rounded_shell_icon(&solid);
        let pixel = |image: &Image, x: usize, y: usize| {
            let i = (y * image.width as usize + x) * 4;
            <[u8; 4]>::try_from(&image.bgra[i..i + 4]).unwrap()
        };
        assert_eq!(pixel(&tile, 0, 0), [0; 4]);
        assert_eq!(pixel(&tile, 32, 32), [48, 72, 245, 255]);
        assert!(
            tile.bgra
                .chunks_exact(4)
                .all(|p| p[..3].iter().all(|&c| c <= p[3]))
        );

        let mut glyph = Image::solid(64, 32, [12, 35, 75]);
        glyph.bgra[..8 * 64 * 4].fill(0);
        let tile = rounded_shell_icon(&glyph);
        assert_eq!((tile.width, tile.height), (64, 64));
        assert_eq!(pixel(&tile, 32, 32), [75, 35, 12, 255]);
        assert!(pixel(&tile, 32, 5)[2] >= 220);
    }

    #[test]
    fn folders_share_art_and_shortcuts_keep_their_own_icons() {
        assert_eq!(
            GroupIcon::for_path(Path::new("folder.zip"), true),
            Some(GroupIcon::Folder)
        );
        assert_eq!(
            GroupIcon::for_path(Path::new("notes.PDF"), false),
            Some(GroupIcon::Document)
        );
        assert_eq!(GroupIcon::for_path(Path::new("Editor.lnk"), false), None);
        assert!(Rc::ptr_eq(
            &GroupIcon::Folder.image(),
            &GroupIcon::Folder.image()
        ));
    }
}
