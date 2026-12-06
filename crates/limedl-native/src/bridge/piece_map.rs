use limedl_types::types::BtPieceInfo;
use slint::{Color, Image, Rgba8Pixel, SharedPixelBuffer};

use crate::Theme;
use crate::i18n::{self, Language};

/// Theme-derived colors used to rasterize the BitTorrent piece map bitmap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PieceMapPalette {
    pub bg: Rgba8Pixel,
    pub completed: Rgba8Pixel,
    pub pending: Rgba8Pixel,
}

impl Default for PieceMapPalette {
    fn default() -> Self {
        Self {
            // Default dark scheme colors matching `Theme.c0b0c0f`, `Theme.c84cc16`, `Theme.c262a31`.
            bg: Rgba8Pixel {
                r: 11,
                g: 12,
                b: 15,
                a: 255,
            },
            completed: Rgba8Pixel {
                r: 132,
                g: 204,
                b: 22,
                a: 255,
            },
            pending: Rgba8Pixel {
                r: 38,
                g: 42,
                b: 49,
                a: 255,
            },
        }
    }
}

impl PieceMapPalette {
    /// Sample the active Slint `Theme` global so the piece map honors light/dark
    /// color mode and the user's selected accent ramp.
    pub fn from_theme(theme: &Theme<'_>) -> Self {
        Self {
            bg: color_to_rgba8(theme.get_c0b0c0f()),
            completed: color_to_rgba8(theme.get_c84cc16()),
            pending: color_to_rgba8(theme.get_c262a31()),
        }
    }
}

fn color_to_rgba8(c: Color) -> Rgba8Pixel {
    Rgba8Pixel {
        r: c.red(),
        g: c.green(),
        b: c.blue(),
        a: c.alpha(),
    }
}

/// Generate a dynamic piece map bitmap image and summary label from `BtPieceInfo` slice.
pub fn generate_piece_map_image(
    pieces: &[BtPieceInfo],
    lang: Language,
    palette: PieceMapPalette,
) -> (Image, String) {
    if pieces.is_empty() {
        let buf = SharedPixelBuffer::<Rgba8Pixel>::new(1, 1);
        return (
            Image::from_rgba8(buf),
            i18n::format_piece_map_summary(0, 0, 0.0, lang),
        );
    }

    let total = pieces.len();
    let completed = pieces.iter().filter(|p| p.completed).count();
    let percent = if total > 0 {
        (completed as f64 / total as f64) * 100.0
    } else {
        0.0
    };

    let summary_text = i18n::format_piece_map_summary(completed, total, percent, lang);

    let cols: u32 = if total > 2000 {
        64
    } else if total > 500 {
        48
    } else if total > 100 {
        32
    } else {
        24
    };

    let rows: u32 = (total as u32).div_ceil(cols).max(1);
    let (cell_size, padding): (u32, u32) = if total > 4000 { (1, 0) } else { (3, 1) };

    let width = cols * cell_size;
    let height = rows * cell_size;

    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(width, height);
    let slice = buffer.make_mut_slice();
    slice.fill(palette.bg);

    for (idx, piece) in pieces.iter().enumerate() {
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;

        let x_start = col * cell_size;
        let y_start = row * cell_size;
        let x_end = (x_start + cell_size).saturating_sub(padding).min(width);
        let y_end = (y_start + cell_size).saturating_sub(padding).min(height);

        let color = if piece.completed {
            palette.completed
        } else {
            palette.pending
        };

        for y in y_start..y_end {
            for x in x_start..x_end {
                let pixel_idx = (y * width + x) as usize;
                if pixel_idx < slice.len() {
                    slice[pixel_idx] = color;
                }
            }
        }
    }

    (Image::from_rgba8(buffer), summary_text)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PieceMapSignature {
    task_id: String,
    total: usize,
    completed: usize,
    lang: Language,
    palette: PieceMapPalette,
    pieces_hash: u64,
}

/// Dirty-check cache for the BT piece map bitmap so unchanged inspector polling
/// frames skip rebuilding and uploading a fresh RGBA buffer.
#[derive(Default)]
pub struct PieceMapCache {
    last: Option<PieceMapSignature>,
}

impl PieceMapCache {
    /// Returns `Some((image, summary))` only when task, piece states, language,
    /// or theme palette changed since the previous call.
    pub fn update_if_changed(
        &mut self,
        task_id: &str,
        pieces: &[BtPieceInfo],
        lang: Language,
        palette: PieceMapPalette,
    ) -> Option<(Image, String)> {
        let completed = pieces.iter().filter(|p| p.completed).count();
        let sig = PieceMapSignature {
            task_id: task_id.to_owned(),
            total: pieces.len(),
            completed,
            lang,
            palette,
            pieces_hash: hash_pieces(pieces),
        };
        if self.last.as_ref() == Some(&sig) {
            return None;
        }
        self.last = Some(sig);
        Some(generate_piece_map_image(pieces, lang, palette))
    }
}

fn hash_pieces(pieces: &[BtPieceInfo]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut word: u64 = 0;
    let mut bit: u32 = 0;
    for p in pieces {
        if p.completed {
            word |= 1u64 << bit;
        }
        bit += 1;
        if bit == 64 {
            h ^= word;
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
            word = 0;
            bit = 0;
        }
    }
    h ^= word;
    h = h.wrapping_mul(0x0000_0100_0000_01B3);
    h ^ (pieces.len() as u64)
}
