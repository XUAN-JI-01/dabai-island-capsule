//! Local recognition of the number below “积分余额” on a WorkBuddy wallet card.
//! Only the final number leaves this module. OCR lines and pixels are never written to disk.
use std::path::Path;

const NO_WALLET: &str =
    "未识别到 WorkBuddy 钱包。请让“积分余额”和“套餐”或“购买积分”同时出现在截图中";
const NO_AMOUNT: &str = "未能确认积分余额，请截取“积分余额”标题及其正下方的完整数字";

#[derive(Default, Clone, Copy)]
struct Box2 {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}
impl Box2 {
    fn union(self, b: Self) -> Self {
        Self {
            left: self.left.min(b.left),
            top: self.top.min(b.top),
            right: self.right.max(b.right),
            bottom: self.bottom.max(b.bottom),
        }
    }
    fn height(self) -> f32 {
        (self.bottom - self.top).max(1.)
    }
}
struct Word {
    text: String,
    area: Box2,
}
type Lines = Vec<Vec<Word>>;

fn clean_text(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{200b}')
        .collect()
}
fn amount_text(s: &str) -> Option<f64> {
    let s: String = s
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '０'..='９' => char::from_u32('0' as u32 + c as u32 - '０' as u32).unwrap(),
            '，' => ',',
            '．' | '。' => '.',
            c => c,
        })
        .collect();
    let s = s.strip_suffix("积分").unwrap_or(&s);
    let (integer, decimal) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
    if decimal
        .is_some_and(|n| n.is_empty() || n.len() > 4 || !n.bytes().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    let mut chunks = integer.split(',');
    let first = chunks.next()?;
    if first.is_empty() || !first.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if integer.contains(',')
        && (first.len() > 3
            || chunks.any(|n| n.len() != 3 || !n.bytes().all(|c| c.is_ascii_digit())))
    {
        return None;
    }
    let amount = s.replace(',', "").parse::<f64>().ok()?;
    (amount.is_finite() && (0.0..=1_000_000_000_000.).contains(&amount)).then_some(amount)
}
fn wallet_label(lines: &Lines) -> Result<Box2, &'static str> {
    let mut label = None;
    let mut markers = Vec::new();
    for words in lines {
        for (i, w) in words.iter().enumerate() {
            let mut text = String::new();
            let mut area = w.area;
            for part in words[i..].iter().take(5) {
                text.push_str(&part.text);
                area = area.union(part.area);
                if ["套餐", "购买积分", "我的钱包", "积分购买", "升级套餐"].contains(&text.as_str())
                {
                    markers.push(area);
                    break;
                }
                if text == "积分余额" {
                    if label.is_some() {
                        return Err(NO_WALLET);
                    }
                    label = Some(area);
                    break;
                }
                if text.chars().count() >= 5 {
                    break;
                }
            }
        }
    }
    label
        .filter(|a| {
            markers.iter().any(|b| {
                let h = a.height();
                (b.left - a.left).abs() < 32. * h && (b.top - a.top).abs() < 10. * h
            })
        })
        .ok_or(NO_WALLET)
}

pub(crate) fn from_image(path: &Path) -> Result<f64, String> {
    #[cfg(windows)]
    {
        use image::ImageReader;
        let reader = ImageReader::open(path)
            .and_then(ImageReader::with_guessed_format)
            .map_err(|_| "无法打开所选钱包截图")?;
        let mut reader = reader;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(16_384);
        limits.max_image_height = Some(16_384);
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        let pixels = reader
            .decode()
            .map_err(|_| "无法解码截图或图片尺寸过大")?
            .into_luma8();
        return from_pixels(&pixels);
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("钱包截图识别需要 Windows 本地 OCR".into())
    }
}

#[cfg(windows)]
pub(crate) fn from_pixels(pixels: &image::GrayImage) -> Result<f64, String> {
    use image::imageops::{self, FilterType};
    use windows::{
        core::HSTRING,
        Globalization::Language,
        Media::Ocr::OcrEngine,
        Win32::{
            Foundation::RPC_E_CHANGED_MODE,
            System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        },
    };
    struct Apartment(bool);
    impl Drop for Apartment {
        fn drop(&mut self) {
            if self.0 {
                unsafe { RoUninitialize() };
            }
        }
    }
    let _apartment = match unsafe { RoInitialize(RO_INIT_MULTITHREADED) } {
        Ok(()) => Apartment(true),
        Err(e) if e.code() == RPC_E_CHANGED_MODE => Apartment(false),
        Err(_) => return Err("无法初始化 Windows 本地 OCR".into()),
    };
    let zh = Language::CreateLanguage(&HSTRING::from("zh-Hans-CN"))
        .map_err(|_| "无法打开中文识别模型")?;
    let engine = OcrEngine::TryCreateFromLanguage(&zh)
        .or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages())
        .map_err(|_| "请在 Windows 的语言设置中安装中文光学字符识别（OCR）")?;
    let (w, h) = pixels.dimensions();
    if w < 20 || h < 12 {
        return Err(NO_WALLET.into());
    }
    let max = OcrEngine::MaxImageDimension().unwrap_or(2600).min(3200) as f32;
    let limit = (max / (w.max(h) as f32)).min((4_000_000. / (w as f32 * h as f32)).sqrt());
    let factors = if w.max(h) < 820 {
        [940., 710., 1200., 600., 1530.].map(|width| width / w.max(h) as f32)
    } else {
        [1.0, 1.45, 0.8, 2.0, 1.2]
    };
    let mut previous = 0;
    let mut found = false;
    for factor in factors {
        let scale = factor.min(limit);
        let size = (
            (w as f32 * scale).round().max(1.) as u32,
            (h as f32 * scale).round().max(1.) as u32,
        );
        if previous == size.0 {
            continue;
        }
        previous = size.0;
        let canvas = imageops::resize(pixels, size.0, size.1, FilterType::CatmullRom);
        let lines = recognize(&engine, &canvas).map_err(|_| "Windows 本地 OCR 无法识别这张截图")?;
        let Ok(label) = wallet_label(&lines) else {
            continue;
        };
        found = true;
        if let Some(line) = NumberLine::locate(pixels, label, scale) {
            if let Some(n) = line.recognize(&engine) {
                return Ok(n);
            }
            if let Some(n) = line.local_english_model() {
                return Ok(n);
            }
        }
    }
    Err(if found { NO_AMOUNT } else { NO_WALLET }.into())
}

#[cfg(windows)]
fn recognize(
    engine: &windows::Media::Ocr::OcrEngine,
    gray: &image::GrayImage,
) -> windows::core::Result<Lines> {
    use windows::{
        Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
        Storage::Streams::DataWriter,
    };
    let writer = DataWriter::new()?;
    writer.WriteBytes(gray.as_raw())?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Gray8,
        gray.width() as i32,
        gray.height() as i32,
    )?;
    let result = engine.RecognizeAsync(&bitmap)?.get()?;
    let mut out = Vec::new();
    for line in result.Lines()? {
        let mut words = Vec::new();
        for w in line.Words()? {
            let r = w.BoundingRect()?;
            words.push(Word {
                text: clean_text(&w.Text()?.to_string_lossy()),
                area: Box2 {
                    left: r.X,
                    top: r.Y,
                    right: r.X + r.Width,
                    bottom: r.Y + r.Height,
                },
            });
        }
        out.push(words);
    }
    Ok(out)
}

#[cfg(windows)]
struct NumberLine {
    pixels: image::GrayImage,
    ink: Box2,
    label_height: f32,
}

/// The selected row must contain the whole number, including punctuation. Bounding its
/// ink independently prevents an OCR result containing only the first digit being accepted.
#[cfg(windows)]
impl NumberLine {
    fn locate(image: &image::GrayImage, label: Box2, scale: f32) -> Option<Self> {
        use image::imageops;
        let height = label.height() / scale;
        let x = (label.left / scale - height * 0.55).round().max(0.) as u32;
        let y = (label.bottom / scale + height * 0.18).round().max(0.) as u32;
        let right = (label.left / scale + height * 14.)
            .round()
            .min(image.width() as f32) as u32;
        let bottom = (label.bottom / scale + height * 2.8)
            .round()
            .min(image.height() as f32) as u32;
        if right <= x + 3 || bottom <= y + 3 {
            return None;
        }
        let region = imageops::crop_imm(image, x, y, right - x, bottom - y).to_image();
        let mut hist = [0u32; 256];
        for &v in region.as_raw() {
            hist[v as usize] += 1;
        }
        let background = hist.iter().enumerate().max_by_key(|(_, n)| *n)?.0 as i32;
        let mut contrast = [0usize; 256];
        for (shade, n) in hist.into_iter().enumerate() {
            contrast[(shade as i32 - background).unsigned_abs() as usize] += n as usize;
        }
        let target = region.as_raw().len().div_ceil(50);
        let mut seen = 0;
        let reference = (0..256).rev().find(|&d| {
            seen += contrast[d];
            seen >= target
        })?;
        if reference < 26 {
            return None;
        }
        let ink_at = |x: u32, y: u32| {
            (region[(x, y)][0] as i32 - background).unsigned_abs() >= (reference as u32 / 2).max(18)
        };
        let mut first = None;
        let mut last = 0;
        for row in 0..region.height() {
            if (0..region.width().min((height * 6.).ceil() as u32))
                .filter(|&c| ink_at(c, row))
                .count()
                >= 2
            {
                if first.is_some() && row > last + 2 {
                    break;
                }
                first.get_or_insert(row);
                last = row;
            }
        }
        let (top, bottom) = (first?, last + 1);
        if ((bottom - top) as f32) < height * 0.42 || (bottom - top) as f32 > height * 2.35 {
            return None;
        }
        let mut first = None;
        let mut last = 0;
        for col in 0..region.width() {
            if (top..bottom).any(|row| ink_at(col, row)) {
                if first.is_some() && (col - last) as f32 > height * 0.9 {
                    break;
                }
                first.get_or_insert(col);
                last = col;
            }
        }
        let (left, right) = (first?, last + 1);
        if left as f32 > height * 1.4 || left == 0 || right >= region.width() {
            return None;
        }
        // Include a neutral margin for the engine while physically excluding the following column.
        let w = region.width().min(right + (height * 3.7).round() as u32);
        let pixels = imageops::crop_imm(&region, 0, 0, w, region.height()).to_image();
        Some(Self {
            pixels,
            ink: Box2 {
                left: left as f32,
                top: top as f32,
                right: right as f32,
                bottom: bottom as f32,
            },
            label_height: height,
        })
    }

    fn recognize(&self, engine: &windows::Media::Ocr::OcrEngine) -> Option<f64> {
        use image::{
            imageops::{self, FilterType},
            GrayImage, Luma,
        };
        let mut votes = Vec::new();
        for glyph_size in [22., 33., 44., 28.] {
            let scale = glyph_size / self.label_height;
            let width = (self.pixels.width() as f32 * scale).round() as u32;
            let height = (self.pixels.height() as f32 * scale).round() as u32;
            if width == 0 || width > 1500 || height == 0 || height > 260 {
                continue;
            }
            let rendered = imageops::resize(&self.pixels, width, height, FilterType::CatmullRom);
            let mut canvas = GrayImage::from_pixel(width + 48, height + 48, Luma([255]));
            imageops::replace(&mut canvas, &rendered, 24, 24);
            let expected = Box2 {
                left: self.ink.left * scale + 24.,
                top: self.ink.top * scale + 24.,
                right: self.ink.right * scale + 24.,
                bottom: self.ink.bottom * scale + 24.,
            };
            if let Ok(lines) = recognize(engine, &canvas) {
                if let Some(value) = whole_line(&lines, expected) {
                    if votes.contains(&value) {
                        return Some(value);
                    }
                    votes.push(value);
                }
            }
        }
        None
    }

    fn local_english_model(&self) -> Option<f64> {
        use image::{
            codecs::png::PngEncoder,
            imageops::{self, FilterType},
            ImageEncoder,
        };
        let path = local_tesseract()?;
        let s = 44. / self.label_height;
        let w = (self.pixels.width() as f32 * s).round() as u32;
        let h = (self.pixels.height() as f32 * s).round() as u32;
        if w == 0 || w > 2300 || h == 0 || h > 340 {
            return None;
        }
        let crop = imageops::resize(&self.pixels, w, h, FilterType::Lanczos3);
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(crop.as_raw(), w, h, image::ExtendedColorType::L8)
            .ok()?;
        let area = Box2 {
            left: self.ink.left * s,
            top: self.ink.top * s,
            right: self.ink.right * s,
            bottom: self.ink.bottom * s,
        };
        let line = external_line(&path, &png, "7", area)?;
        (external_line(&path, &png, "6", area)? == line).then_some(line)
    }
}

fn whole_line(lines: &Lines, bounds: Box2) -> Option<f64> {
    let mut words: Vec<_> = lines
        .iter()
        .flatten()
        .filter(|w| {
            w.area.right >= bounds.left - 2.
                && w.area.left <= bounds.right + 2.
                && w.area.top <= bounds.bottom + 2.
                && w.area.bottom >= bounds.top - 2.
        })
        .collect();
    words.sort_by(|a, b| a.area.left.total_cmp(&b.area.left));
    let tolerance = bounds.height() * 0.22 + 1.;
    if words.first()?.area.left > bounds.left + tolerance
        || words.last()?.area.right < bounds.right - tolerance
    {
        return None;
    }
    if words
        .windows(2)
        .any(|pair| pair[1].area.left - pair[0].area.right > bounds.height() * 0.58)
    {
        return None;
    }
    let text = words
        .into_iter()
        .map(|w| w.text.as_str())
        .collect::<String>()
        .replace('·', ".");
    amount_text(&text)
}

#[cfg(windows)]
fn local_tesseract() -> Option<std::path::PathBuf> {
    use windows::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath, KF_FLAG_DEFAULT},
    };
    let folder =
        unsafe { SHGetKnownFolderPath(&FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, None) }.ok()?;
    let path = unsafe { folder.to_string() };
    unsafe { CoTaskMemFree(Some(folder.as_ptr().cast())) };
    let path = std::path::PathBuf::from(path.ok()?)
        .join("Tesseract-OCR")
        .join("tesseract.exe");
    (path.is_file() && path.parent()?.join("tessdata/eng.traineddata").is_file()).then_some(path)
}

#[cfg(windows)]
fn external_line(executable: &Path, png: &[u8], psm: &str, area: Box2) -> Option<f64> {
    use std::{
        io::{Read, Write},
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let dir = executable.parent()?;
    let mut child = Command::new(executable)
        .current_dir(dir)
        .env_remove("TESSDATA_PREFIX")
        .args(["stdin", "stdout", "--tessdata-dir"])
        .arg(dir.join("tessdata"))
        .args([
            "-l",
            "eng",
            "--psm",
            psm,
            "-c",
            "tessedit_char_whitelist=0123456789,.",
            "tsv",
        ])
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let input = png.to_vec();
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let deadline = Instant::now() + Duration::from_secs(3);
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    writer.join().ok()?.ok()?;
    if !status?.success() {
        return None;
    }
    let mut output = String::new();
    child
        .stdout
        .take()?
        .take(4097)
        .read_to_string(&mut output)
        .ok()?;
    if output.len() >= 4097 {
        return None;
    }
    let mut words = Vec::new();
    for line in output.lines().skip(1) {
        let fields: Vec<_> = line.trim_end().splitn(12, '\t').collect();
        if fields.len() != 12 || fields[0] != "5" || fields[11].is_empty() {
            continue;
        }
        let left: f32 = fields[6].parse().ok()?;
        let top: f32 = fields[7].parse().ok()?;
        let width: f32 = fields[8].parse().ok()?;
        let height: f32 = fields[9].parse().ok()?;
        words.push(Word {
            text: fields[11].into(),
            area: Box2 {
                left,
                top,
                right: left + width,
                bottom: top + height,
            },
        });
    }
    whole_line(&vec![words], area)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn word(text: &str, x: f32, y: f32, w: f32) -> Word {
        Word {
            text: text.into(),
            area: Box2 {
                left: x,
                top: y,
                right: x + w,
                bottom: y + 10.,
            },
        }
    }
    #[test]
    fn requires_a_wallet_marker_near_the_actual_balance_label() {
        assert!(wallet_label(&vec![
            vec![word("积分", 10., 20., 15.), word("余额", 25., 20., 14.)],
            vec![word("购买积分", 12., 50., 29.)]
        ])
        .is_ok());
        assert!(wallet_label(&vec![
            vec![word("积分余额", 10., 20., 32.)],
            vec![word("套餐", 550., 20., 15.)]
        ])
        .is_err());
        assert!(wallet_label(&vec![vec![
            word("积分余额", 10., 20., 32.),
            word("积分余额", 50., 20., 32.),
            word("套餐", 80., 22., 14.)
        ]])
        .is_err());
    }
    #[test]
    fn accepts_complete_amount_with_localized_punctuation() {
        let row = vec![
            word("１", 0., 0., 5.),
            word("，", 5., 0., 2.),
            word("437", 7., 0., 15.),
            word("．", 22., 0., 2.),
            word("02", 24., 0., 10.),
        ];
        assert_eq!(
            whole_line(
                &vec![row],
                Box2 {
                    left: 0.,
                    top: 0.,
                    right: 34.,
                    bottom: 10.
                }
            ),
            Some(1437.02)
        );
        assert_eq!(amount_text("0"), Some(0.));
        assert_eq!(amount_text("9,12.5"), None);
    }
    #[test]
    fn rejects_a_leading_digit_or_substitution_or_internal_gap() {
        let bounds = Box2 {
            left: 0.,
            top: 0.,
            right: 31.,
            bottom: 10.,
        };
        assert_eq!(whole_line(&vec![vec![word("8", 0., 0., 5.)]], bounds), None);
        assert_eq!(
            whole_line(
                &vec![vec![word("8", 0., 0., 6.), word("93", 23., 0., 8.)]],
                bounds
            ),
            None
        );
        assert_eq!(
            whole_line(&vec![vec![word("5L.10", 0., 0., 31.)]], bounds),
            None
        );
        assert_eq!(
            whole_line(&vec![vec![word("9.80", 0., 0., 31.)]], bounds),
            Some(9.8)
        );
    }
}
