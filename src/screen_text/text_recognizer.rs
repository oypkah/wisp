//! Text recognition by Windows itself, which works offline.

use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::{OcrEngine, OcrLine};
use windows::Storage::Streams::DataWriter;
use windows::core::Result;

use crate::constants::screen_text_constants::{
    ENLARGEMENT_FACTOR, RECOGNIZED_LINE_BREAK, SPACELESS_SCRIPT_RANGES, SURROUNDINGS_WIDTH_PX,
};
use crate::domain::geometry::PhysicalRect;
use crate::screen_text::screen_image::ScreenImage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecognitionFailure {
    NoText,
    /// Windows has no recognition language installed.
    NoLanguage,
}

/// Plain pixels, which unlike a `ScreenImage` can move to another thread.
pub struct RecognitionImage {
    width: i32,
    height: i32,
    pixel_bytes: Vec<u8>,
    /// The part framed by the user, without its surroundings.
    framed_region: PhysicalRect,
}

impl RecognitionImage {
    /// `region` is relative to `screen_image`.
    pub fn from_region(screen_image: &ScreenImage, region: PhysicalRect) -> Result<Self> {
        let visible = region
            .expanded(SURROUNDINGS_WIDTH_PX)
            .intersection(screen_image.bounds());
        let maximum_side = OcrEngine::MaxImageDimension()? as i32;
        let factor = if visible.width().max(visible.height()) * ENLARGEMENT_FACTOR <= maximum_side {
            ENLARGEMENT_FACTOR
        } else {
            1
        };
        let image = screen_image.enlarged_region(visible, factor)?;
        Ok(Self {
            width: image.bounds().width(),
            height: image.bounds().height(),
            pixel_bytes: image.pixels().iter().flat_map(|pixel| pixel.to_le_bytes()).collect(),
            framed_region: PhysicalRect::new(
                (region.left - visible.left) * factor,
                (region.top - visible.top) * factor,
                (region.right - visible.left) * factor,
                (region.bottom - visible.top) * factor,
            ),
        })
    }
}

/// Takes a moment, so it must not run on the thread that draws the windows.
pub fn recognize_text(image: &RecognitionImage) -> std::result::Result<String, RecognitionFailure> {
    let engine = create_engine().ok_or(RecognitionFailure::NoLanguage)?;
    run_engine(&engine, image)
        .ok()
        .filter(|text| !text.is_empty())
        .ok_or(RecognitionFailure::NoText)
}

/// Prefers the languages of the user over any other language that is installed.
fn create_engine() -> Option<OcrEngine> {
    OcrEngine::TryCreateFromUserProfileLanguages().ok().or_else(|| {
        let language = OcrEngine::AvailableRecognizerLanguages().ok()?.GetAt(0).ok()?;
        OcrEngine::TryCreateFromLanguage(&language).ok()
    })
}

fn run_engine(engine: &OcrEngine, image: &RecognitionImage) -> Result<String> {
    let writer = DataWriter::new()?;
    writer.WriteBytes(&image.pixel_bytes)?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        image.width,
        image.height,
        BitmapAlphaMode::Ignore,
    )?;
    let mut lines = Vec::new();
    for line in engine.RecognizeAsync(&bitmap)?.join()?.Lines()? {
        let words = words_inside(&line, image.framed_region)?;
        if !words.is_empty() {
            lines.push(remove_spaces_in_spaceless_scripts(&words.join(" ")));
        }
    }
    Ok(lines.join(RECOGNIZED_LINE_BREAK))
}

/// A word belongs to the region that contains its center.
fn words_inside(line: &OcrLine, region: PhysicalRect) -> Result<Vec<String>> {
    let mut words = Vec::new();
    for word in line.Words()? {
        let bounds = word.BoundingRect()?;
        let center_x = (bounds.X + bounds.Width * 0.5) as i32;
        let center_y = (bounds.Y + bounds.Height * 0.5) as i32;
        if (region.left..region.right).contains(&center_x)
            && (region.top..region.bottom).contains(&center_y)
        {
            words.push(word.Text()?.to_string_lossy());
        }
    }
    Ok(words)
}

/// Windows reports every Chinese and Japanese character as a word of its own.
fn remove_spaces_in_spaceless_scripts(line: &str) -> String {
    let characters: Vec<char> = line.chars().collect();
    let is_spaceless = |index: Option<usize>| {
        index
            .and_then(|index| characters.get(index))
            .is_some_and(|character| {
                SPACELESS_SCRIPT_RANGES.iter().any(|range| range.contains(character))
            })
    };
    characters
        .iter()
        .enumerate()
        .filter(|&(index, &character)| {
            let is_between_spaceless =
                is_spaceless(index.checked_sub(1)) && is_spaceless(Some(index + 1));
            character != ' ' || !is_between_spaceless
        })
        .map(|(_, &character)| character)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_disappear_only_between_chinese_and_japanese_characters() {
        let cleaned = remove_spaces_in_spaceless_scripts;
        assert_eq!(cleaned("日 本 語 の テ ス ト"), "日本語のテスト");
        assert_eq!(cleaned("Wisp を 使 う"), "Wisp を使う");
        assert_eq!(cleaned("100 + 25"), "100 + 25");
        assert_eq!(cleaned("한국어 문장"), "한국어 문장");
    }
}
