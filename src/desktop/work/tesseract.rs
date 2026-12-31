//! Use word boxes to compare a difficult token with a single-language pass.
//! Keep the layout, numbers and surrounding words from the original result.
use super::{ocr::Page, pet, run_ocr, Command};

struct Word<'a> {
    line: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    confidence: f32,
    text: &'a str,
}

fn words(tsv: &str) -> Vec<Word<'_>> {
    let mut line = 0;
    tsv.lines()
        .filter_map(|row| {
            let mut cols = row.splitn(12, '\t');
            match cols.next()? {
                "4" => {
                    line += 1;
                    return None;
                }
                "5" => {}
                _ => return None,
            }
            let w = Word {
                line,
                x: cols.nth(5)?.parse().ok()?,
                y: cols.next()?.parse().ok()?,
                w: cols.next()?.parse().ok()?,
                h: cols.next()?.parse().ok()?,
                confidence: cols.next()?.parse().ok()?,
                text: cols.next()?.trim(),
            };
            (!w.text.is_empty() && w.w > 0 && w.h > 0 && (0.0..=100.).contains(&w.confidence))
                .then_some(w)
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Language {
    Chinese,
    English,
}
impl Word<'_> {
    fn retry(&self) -> Option<Language> {
        let t = self.text;
        if self.confidence > 70. || !t.is_ascii() || !t.bytes().any(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        if t.len() >= 4 && t.contains(['/', '.', '@', '_', '-', '\\']) {
            return Some(Language::English);
        }
        // Chinese glyphs decoded as a short run of wide Latin letters.
        if t.len() >= 2
            && t.bytes().all(|b| b.is_ascii_alphabetic())
            && self.w as f32 >= 0.76 * self.h as f32 * t.len() as f32
        {
            return Some(Language::Chinese);
        }
        None
    }
    fn alternative(&self, candidates: &[Word], lang: Language) -> Option<String> {
        if self.retry() != Some(lang) {
            return None;
        }
        let right = self.x + self.w;
        let mut parts = candidates
            .iter()
            .filter(|c| {
                let cy = c.y + c.h / 2;
                let cx = c.x + c.w / 2;
                cy >= self.y && cy < self.y + self.h && cx >= self.x && c.x < right
            })
            .peekable();
        let first = parts.peek()?;
        let line = first.line;
        if (first.x - self.x).abs() > self.h / 3 {
            return None;
        }
        let mut end = self.x;
        let mut replacement = String::new();
        let mut score = 0.;
        let mut count = 0;
        for part in parts {
            if part.line != line || part.confidence < 65. {
                return None;
            }
            match lang {
                Language::Chinese
                    if !part
                        .text
                        .chars()
                        .all(|c| ('\u{3400}'..='\u{9fff}').contains(&c)) =>
                {
                    return None
                }
                Language::English if !replacement.is_empty() || !part.text.is_ascii() => {
                    return None
                }
                _ => {}
            }
            count += 1;
            score += part.confidence;
            replacement.push_str(part.text);
            end = part.x + part.w;
        }
        // The Chinese model sometimes expands the final box beyond the ink.
        let tolerance = if lang == Language::Chinese {
            self.h
        } else {
            self.h / 3
        };
        if lang == Language::Chinese
            && (self.w - replacement.chars().count() as i32 * self.h).abs() > self.h * 2 / 3
        {
            return None;
        }
        if (end - right).abs() > tolerance
            || score < (self.confidence + 12.).max(68.) * count as f32
        {
            return None;
        }
        if lang == Language::English {
            // A speculative reading must not change an existing number or
            // discard the @ in an address. A missed digit can still be added.
            let mut digits = replacement.bytes().filter(u8::is_ascii_digit);
            if !self
                .text
                .bytes()
                .filter(u8::is_ascii_digit)
                .all(|d| digits.any(|b| b == d))
                || (self.text.contains('@') && !replacement.contains('@'))
            {
                return None;
            }
        }
        Some(replacement)
    }
}

// A binary PGM fits directly in Tesseract's stdin. For a Latin-only retry
// mask other scripts, keeping the same coordinate system for box matching.
fn pgm(page: &Page, isolate: Option<&[Word]>) -> Vec<u8> {
    let header = format!("P5\n{} {}\n255\n", page.w, page.h);
    let mut data = Vec::with_capacity(header.len() + page.gray.len());
    data.extend(header.as_bytes());
    if let Some(words) = isolate {
        data.resize(header.len() + page.gray.len(), 255);
        let dst = &mut data[header.len()..];
        for word in words
            .iter()
            .filter(|w| w.retry() == Some(Language::English))
        {
            let x = (word.x - 3).max(0) as usize;
            let right = ((word.x + word.w + 3) as usize).min(page.w);
            let bottom = ((word.y + word.h + 3) as usize).min(page.h);
            if right <= x {
                continue;
            }
            for y in (word.y - 3).max(0) as usize..bottom {
                let span = y * page.w + x..y * page.w + right;
                dst[span.clone()].copy_from_slice(&page.gray[span]);
            }
        }
    } else {
        data.extend_from_slice(&page.gray);
    }
    data
}

fn pass(data: &[u8], mode: &str, language: &str) -> Result<String, &'static str> {
    let mut c = Command::new("tesseract");
    let dir = pet::save_path().with_file_name("tessdata");
    if dir.join("chi_sim.traineddata").is_file()
        && (language != "eng" || dir.join("eng.traineddata").is_file())
    {
        c.arg("--tessdata-dir").arg(dir);
    }
    c.args([
        "stdin",
        "stdout",
        "-l",
        language,
        "--dpi",
        "300",
        "--psm",
        mode,
        "-c",
        "tessedit_create_tsv=1",
    ]);
    c.env("OMP_THREAD_LIMIT", "2");
    run_ocr(c, data, "请安装 Tesseract 和中英文语言包")
}

pub(super) fn read(page: &Page) -> Result<String, &'static str> {
    let mode = if page.single { "7" } else { "6" };
    let data = pgm(page, None);
    let primary = pass(&data, mode, "chi_sim+eng")?;
    let original = words(&primary);
    // Bound both additional OCR work and box matching on large screenshots.
    let retry = if page.gray.len() <= 2_000_000 && original.len() <= 256 {
        original
            .iter()
            .filter_map(|w| Some((w.confidence, w.retry()?)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, lang)| lang)
    } else {
        None
    };
    let second = match retry {
        Some(Language::Chinese) => pass(&data, mode, "chi_sim").ok(),
        Some(Language::English) => pass(&pgm(page, Some(&original)), mode, "eng").ok(),
        None if original.is_empty() && page.gray.len() <= 2_000_000 => {
            pass(&data, "11", "chi_sim+eng").ok()
        }
        None => None,
    };
    let other = words(second.as_deref().unwrap_or_default());
    if original.is_empty() {
        return Ok(layout(&other, None, &[]));
    }
    Ok(layout(&original, retry, &other))
}

fn layout(original: &[Word], retry: Option<Language>, other: &[Word]) -> String {
    let mut out = String::new();
    let mut previous: Option<&Word> = None;
    for w in original {
        if let Some(prev) = previous {
            let gap = w.x - (prev.x + prev.w);
            if w.line != prev.line {
                out.push('\n');
            } else if gap >= prev.h.max(w.h) {
                out.push('\t');
            } else if !w
                .text
                .starts_with([',', '.', ':', ';', '!', '?', ')', ']', '}', '_'])
                && !prev.text.ends_with(['(', '[', '{', '_'])
            {
                out.push(' ');
            }
        }
        previous = Some(w);
        let replacement = retry.and_then(|lang| w.alternative(other, lang));
        out.push_str(replacement.as_deref().unwrap_or(w.text));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tsv_preserves_lines_and_column_gaps() {
        let result = words(concat!(
            "level\tpage_num\n4\t1\n",
            "5\t1\t1\t1\t1\t1\t15\t12\t32\t20\t94.35\t版本\n",
            "5\t1\t1\t1\t1\t2\t48\t12\t5\t20\t94\t:\n",
            "5\t1\t1\t1\t1\t3\t57\t12\t85\t20\t93\t2.0.1\n",
            "4\t1\n5\t1\t1\t1\t2\t1\t15\t48\t32\t20\t91\t总计\n",
            "5\t1\t1\t1\t2\t2\t80\t48\t21\t20\t78\t30\n",
            "5\ttruncated\n",
        ));
        assert_eq!(layout(&result, None, &[]), "版本: 2.0.1\n总计\t30");
    }

    fn word(text: &str, confidence: f32, x: i32, w: i32) -> Word<'_> {
        Word {
            line: 1,
            x,
            y: 24,
            w,
            h: 20,
            confidence,
            text,
        }
    }
    #[test]
    fn accepts_only_matching_confident_alternatives() {
        let first = [word("/usr/binx2", 36., 30, 140)];
        let retry = |text, score, x| {
            layout(
                &first,
                Some(Language::English),
                &[word(text, score, x, 140)],
            )
        };
        assert_eq!(retry("/usr/bin/2", 91., 30), "/usr/bin/2");
        assert_eq!(retry("/usr/bin/2", 41., 30), "/usr/binx2");
        assert_eq!(retry("/usr/bin/2", 91., 80), "/usr/binx2");
        assert_eq!(retry("/usr/bin/7", 97., 30), "/usr/binx2");
        assert!(word("2026-12-30", 20., 30, 140).retry().is_none());
        let original = [word("AB", 40., 10, 40)];
        let other = [word("文", 90., 10, 20), word("字", 91., 30, 20)];
        assert_eq!(layout(&original, Some(Language::Chinese), &other), "文字");
        assert_eq!(
            layout(&original, Some(Language::Chinese), &other[..1]),
            "AB"
        );
    }
    #[test]
    fn retry_mask_keeps_only_uncertain_latin_regions() {
        let page = Page {
            w: 160,
            h: 50,
            gray: vec![25; 160 * 50],
            single: true,
        };
        let data = pgm(
            &page,
            Some(&[word("中文", 50., 0, 30), word("v1.23", 40., 60, 50)]),
        );
        let samples = data.strip_prefix(b"P5\n160 50\n255\n").unwrap();
        assert_eq!(samples.len(), 160 * 50);
        assert_eq!(samples[160 * 35 + 20], 255);
        assert_eq!(samples[160 * 35 + 70], 25);
        assert_eq!(samples[160 * 35 + 130], 255);
    }
}
