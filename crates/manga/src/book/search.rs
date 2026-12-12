//! Looking for words in a whole book: the exact words first, and if they are nowhere, the nearest words (a typo, a different spelling).
//!
//! The text of the book is read once and kept: a search then scans plain text, not a zip file of styled pages. Reading it is the
//! slow part (about the cost of one search the old way), so the first search of a book pays that, and every search after it is only
//! the scan. Chapters are read a few at a time, on several threads, and only as far as a search needs them. The kept text is let go
//! when no search has used it for a minute, so a book left behind does not stay in memory.

use super::{BookFile, Chapter, Kind, open};
use neo_frizbee::{Config, Matcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// One place a search found: where it is, how long it is, and the words around it.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub chapter: u32,
    pub offset: u32,
    /// How long the found words are, in the units positions are counted in.
    pub length: u32,
    pub snippet: String,
    /// The words found are near the ones asked for, not the same.
    pub similar: bool,
}

/// How long the kept text of a book waits for another search before it is let go.
const KEEP: Duration = Duration::from_secs(60);

/// A word in a piece of text: where it begins and ends, in bytes and in characters.
struct Word {
    bytes: (u32, u32),
    chars: (u32, u32),
}

/// One block of text of the book, ready to be searched.
struct Piece {
    chapter: u32,
    /// Where the block starts in its chapter, in UTF-16 units.
    start: u32,
    text: String,
    /// The same text with every character folded (see `fold`), so there is one character for each one in `text`.
    folded: String,
    ascii: bool,
    words: Vec<Word>,
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// The blocks of text of one chapter, in order.
fn pieces_of(chapter: &Chapter, index: usize) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for block in &chapter.blocks {
        let Kind::Text(runs) = &block.kind else {
            continue;
        };
        let text: String = runs.iter().map(|run| run.text.as_str()).collect();
        if text.is_empty() {
            continue;
        }
        pieces.push(Piece {
            chapter: index as u32,
            start: block.start,
            folded: text.chars().map(fold).collect(),
            ascii: text.is_ascii(),
            words: words_of(&text),
            text,
        });
    }
    pieces
}

/// Where each word begins and ends, in bytes and in characters.
fn words_of(text: &str) -> Vec<Word> {
    let mut words = Vec::new();
    let mut start: Option<(usize, usize)> = None;
    let mut chars = 0;
    for (byte, c) in text.char_indices() {
        let inside = c.is_alphanumeric() || (c == '\'' || c == '’') && start.is_some();
        match (inside, start) {
            (true, None) => start = Some((byte, chars)),
            (false, Some((from, at))) => {
                words.push(Word {
                    bytes: (from as u32, byte as u32),
                    chars: (at as u32, chars as u32),
                });
                start = None;
            }
            _ => {}
        }
        chars += 1;
    }
    if let Some((from, at)) = start {
        words.push(Word {
            bytes: (from as u32, text.len() as u32),
            chars: (at as u32, chars as u32),
        });
    }
    words
}

/// Every run of a given number of words in the book, each different text once. A word met a thousand times is matched once.
struct Windows {
    words: usize,
    /// How many pieces there were when it was made.
    pieces: usize,
    unique: Vec<Unique>,
    /// For each piece, for each place a run of words can begin: which text it is.
    ids: Vec<u32>,
    /// Where each piece's ids begin in `ids`, and one more at the end.
    offsets: Vec<usize>,
}

struct Unique {
    piece: u32,
    bytes: (u32, u32),
    chars: u32,
}

impl Windows {
    fn make(pieces: &[Piece], words: usize) -> Windows {
        let mut seen: HashMap<&str, u32> = HashMap::new();
        let mut unique = Vec::new();
        let mut ids = Vec::new();
        let mut offsets = vec![0];
        for (at, piece) in pieces.iter().enumerate() {
            if piece.words.len() >= words {
                for first in 0..=piece.words.len() - words {
                    let (from, to) = (
                        piece.words[first].bytes.0,
                        piece.words[first + words - 1].bytes.1,
                    );
                    let text = &piece.text[from as usize..to as usize];
                    let next = unique.len() as u32;
                    let id = *seen.entry(text).or_insert(next);
                    if id == next {
                        let chars =
                            piece.words[first + words - 1].chars.1 - piece.words[first].chars.0;
                        unique.push(Unique {
                            piece: at as u32,
                            bytes: (from, to),
                            chars,
                        });
                    }
                    ids.push(id);
                }
            }
            offsets.push(ids.len());
        }
        Windows {
            words,
            pieces: pieces.len(),
            unique,
            ids,
            offsets,
        }
    }
}

/// The text of the pieces read so far, and what is kept to search them.
struct Text {
    pieces: Vec<Piece>,
    /// All the folded text in one string, a NUL after each piece, so one scan covers the book.
    joined: String,
    /// Where each piece begins in `joined`.
    bases: Vec<usize>,
    /// For each number of words in a search, the runs of that many words (the last few asked for).
    windows: Vec<Windows>,
}

impl Text {
    fn new() -> Text {
        Text {
            pieces: Vec::new(),
            joined: String::new(),
            bases: Vec::new(),
            windows: Vec::new(),
        }
    }

    fn add(&mut self, pieces: Vec<Piece>) {
        for piece in pieces {
            self.bases.push(self.joined.len());
            self.joined.push_str(&piece.folded);
            self.joined.push('\0');
            self.pieces.push(piece);
        }
    }
}

/// What a thread read: each chapter it could read, with its pieces.
type Read = Vec<(usize, Vec<Piece>)>;

/// A book's text, read chapter by chapter as searches need it.
struct Book {
    path: PathBuf,
    chapters: usize,
    /// One open copy of the book for each thread that reads it.
    files: Vec<Option<Box<dyn BookFile>>>,
    /// Chapters before this one are in `text`.
    read: usize,
    text: Text,
}

impl Book {
    fn new(path: &Path) -> anyhow::Result<Book> {
        let first = open(path)?;
        let chapters = first.chapters();
        let workers = std::thread::available_parallelism()
            .map_or(2, |count| count.get())
            .clamp(1, 8)
            .min(chapters.max(1));
        let mut files: Vec<Option<Box<dyn BookFile>>> = (0..workers).map(|_| None).collect();
        files[0] = Some(first);
        Ok(Book {
            path: path.to_path_buf(),
            chapters,
            files,
            read: 0,
            text: Text::new(),
        })
    }

    /// Reads the next chapters (two for each thread), each thread with its own open copy of the book.
    fn read_more(&mut self) -> anyhow::Result<()> {
        let workers = self.files.len();
        let from = self.read;
        let to = (from + workers * 2).min(self.chapters);
        let path = &self.path;
        let found: Vec<anyhow::Result<Read>> = std::thread::scope(|scope| {
            let threads: Vec<_> = self
                .files
                .iter_mut()
                .enumerate()
                .map(|(worker, file)| {
                    scope.spawn(move || {
                        if file.is_none() && (from + worker..to).step_by(workers).next().is_some() {
                            *file = Some(open(path)?);
                        }
                        let mut mine = Vec::new();
                        for index in (from + worker..to).step_by(workers) {
                            // A chapter that cannot be read is passed over, not the end of the search.
                            let Some(Ok(chapter)) = file.as_mut().map(|book| book.chapter(index))
                            else {
                                continue;
                            };
                            mine.push((index, pieces_of(&chapter, index)));
                        }
                        Ok(mine)
                    })
                })
                .collect();
            threads
                .into_iter()
                .map(|thread| {
                    thread
                        .join()
                        .unwrap_or_else(|_| Err(anyhow::anyhow!("a search stopped")))
                })
                .collect()
        });
        let mut chapters = Vec::new();
        for part in found {
            chapters.extend(part?);
        }
        chapters.sort_by_key(|(index, _)| *index);
        for (_, pieces) in chapters {
            self.text.add(pieces);
        }
        self.read = to;
        Ok(())
    }

    /// Every place in the book where `query` is written, in reading order, up to `limit`.
    fn exact(&mut self, query: &str, limit: usize) -> anyhow::Result<Vec<Hit>> {
        let needle: String = query.chars().map(fold).collect();
        let needle_chars = needle.chars().count();
        let mut hits = Vec::new();
        // The scan goes on from this byte of `joined`. A find cannot run over the NUL between two pieces (the words asked for hold
        // none, or `exact_each` is used).
        let mut from = 0;
        while hits.len() < limit {
            let Some(found) = self.text.joined[from..].find(&needle) else {
                // Everything read has been scanned: read on, or that is all.
                from = self.text.joined.len();
                if self.read == self.chapters {
                    break;
                }
                self.read_more()?;
                continue;
            };
            let text = &self.text;
            let byte = from + found;
            let at = text.bases.partition_point(|&base| base <= byte) - 1;
            let piece = &text.pieces[at];
            let local = byte - text.bases[at];
            let before = if piece.ascii {
                local
            } else {
                piece.folded[..local].chars().count()
            };
            hits.extend(hits_of(piece, &[(before, needle_chars)], false));
            from = byte + needle.len();
        }
        hits.truncate(limit);
        Ok(hits)
    }

    /// The same, piece by piece: for words that hold a NUL, which `joined` uses to tell pieces apart.
    fn exact_each(&mut self, query: &str, limit: usize) -> anyhow::Result<Vec<Hit>> {
        let needle: String = query.chars().map(fold).collect();
        let needle_chars = needle.chars().count();
        let mut hits = Vec::new();
        let mut at = 0;
        while hits.len() < limit {
            if at == self.text.pieces.len() {
                if self.read == self.chapters {
                    break;
                }
                self.read_more()?;
                continue;
            }
            let piece = &self.text.pieces[at];
            hits.extend(hits_of(
                piece,
                &exact_in(piece, &needle, needle_chars),
                false,
            ));
            at += 1;
        }
        hits.truncate(limit);
        Ok(hits)
    }

    /// The same for the nearest words: a typo or two away.
    fn similar(&mut self, query: &str, limit: usize) -> anyhow::Result<Vec<Hit>> {
        while self.read < self.chapters {
            self.read_more()?;
        }
        Ok(near(&mut self.text, query, limit))
    }
}

/// Where `needle` is written in the piece, as (start, length) in characters, one after another and never overlapping.
fn exact_in(piece: &Piece, needle: &str, needle_chars: usize) -> Vec<(usize, usize)> {
    let mut places = Vec::new();
    let (mut from, mut chars_before) = (0, 0);
    while let Some(found) = piece.folded[from..].find(needle) {
        let byte = from + found;
        let at = if piece.ascii {
            byte
        } else {
            chars_before + piece.folded[from..byte].chars().count()
        };
        places.push((at, needle_chars));
        from = byte + needle.len();
        chars_before = at + needle_chars;
    }
    places
}

/// The hits for places (start, length in characters) in a piece, in the order given.
fn hits_of(piece: &Piece, places: &[(usize, usize)], similar: bool) -> Vec<Hit> {
    if places.is_empty() {
        return Vec::new();
    }
    let chars: Vec<char> = if piece.ascii {
        Vec::new()
    } else {
        piece.text.chars().collect()
    };
    places
        .iter()
        .map(|&(at, length)| {
            let (before, units, snippet) = if piece.ascii {
                (at, length, ascii_snippet(&piece.text, at, length))
            } else {
                let before: usize = chars[..at].iter().map(|c| c.len_utf16()).sum();
                let units: usize = chars[at..at + length].iter().map(|c| c.len_utf16()).sum();
                (before, units, snippet(&chars, at, length))
            };
            Hit {
                chapter: piece.chapter,
                offset: piece.start + before as u32,
                length: units as u32,
                snippet,
                similar,
            }
        })
        .collect()
}

/// The finds for the nearest words in all the pieces: the words (or runs of as many words as the query has) that are nearly the
/// query. "Nearly" is a typo or two, by the fuzzy matcher, and a length near the query's: a word that merely contains its letters
/// in order is not near. In one piece the nearest come first.
fn near(text: &mut Text, query: &str, limit: usize) -> Vec<Hit> {
    let needle: Vec<char> = query.chars().map(fold).collect();
    let wanted: String = needle.iter().collect();
    let words = needle
        .split(|c| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .count()
        .max(1);
    let typos = (needle.len() / 4).clamp(1, 2);
    text.windows.retain(|made| made.pieces == text.pieces.len());
    if !text.windows.iter().any(|made| made.words == words) {
        if text.windows.len() >= 3 {
            text.windows.clear();
        }
        text.windows.push(Windows::make(&text.pieces, words));
    }
    let windows = text
        .windows
        .iter()
        .find(|made| made.words == words)
        .unwrap();
    // The length may differ by no more than the typos allowed.
    let (mut texts, mut ids) = (Vec::new(), Vec::new());
    for (id, unique) in windows.unique.iter().enumerate() {
        if (unique.chars as usize).abs_diff(needle.len()) <= typos {
            texts.push(
                &text.pieces[unique.piece as usize].text
                    [unique.bytes.0 as usize..unique.bytes.1 as usize],
            );
            ids.push(id);
        }
    }
    const NONE: u32 = u32::MAX;
    let mut scores = vec![NONE; windows.unique.len()];
    for (index, score) in matched(&wanted, typos, &texts) {
        scores[ids[index]] = score;
    }
    let mut hits = Vec::new();
    for (at, piece) in text.pieces.iter().enumerate() {
        let mut found: Vec<(u32, usize)> = windows.ids
            [windows.offsets[at]..windows.offsets[at + 1]]
            .iter()
            .enumerate()
            .filter(|&(_, &id)| scores[id as usize] != NONE)
            .map(|(first, &id)| (scores[id as usize], first))
            .collect();
        if found.is_empty() {
            continue;
        }
        // The best match first; among equals, the one that comes first.
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let places: Vec<(usize, usize)> = found
            .iter()
            .map(|&(_, first)| {
                let (from, to) = (&piece.words[first], &piece.words[first + words - 1]);
                (from.chars.0 as usize, (to.chars.1 - from.chars.0) as usize)
            })
            .collect();
        hits.extend(hits_of(piece, &places, true));
        if hits.len() >= limit {
            break;
        }
    }
    hits.truncate(limit);
    hits
}

/// How near each of the texts is to `wanted`, for the ones that are near enough: (index in `texts`, score). Every text is judged on
/// its own, so a long list is shared out over threads and the answers are the same.
fn matched(wanted: &str, typos: usize, texts: &[&str]) -> Vec<(usize, u32)> {
    let config = Config::default().max_typos(Some(typos as u16));
    let threads = std::thread::available_parallelism()
        .map_or(1, |count| count.get())
        .clamp(1, 8);
    let size = texts.len().div_ceil(threads).max(2000);
    std::thread::scope(|scope| {
        let parts: Vec<_> = texts
            .chunks(size)
            .enumerate()
            .map(|(part, chunk)| {
                let config = &config;
                scope.spawn(move || {
                    let mut matcher = Matcher::new(wanted, config);
                    let found: Vec<(usize, u32)> = matcher
                        .match_list(chunk)
                        .into_iter()
                        .map(|found| (part * size + found.index as usize, found.score as u32))
                        .collect();
                    found
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|part| {
                part.join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    })
}

/// The text of books being searched: the last one, until a minute passes without a search.
struct Kept {
    /// Which file it is: where it is, how big and when it changed.
    file: (PathBuf, u64, Option<SystemTime>),
    book: Arc<Mutex<Book>>,
    last_used: Instant,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

/// The book to search at `path`: the kept text of it, or a new one (which is then kept).
fn book_at(path: &Path) -> anyhow::Result<Arc<Mutex<Book>>> {
    let file = std::fs::metadata(path)
        .ok()
        .map(|meta| (path.to_path_buf(), meta.len(), meta.modified().ok()));
    let mut kept = KEPT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let (Some(file), Some(now)) = (&file, kept.as_mut())
        && now.file == *file
    {
        now.last_used = Instant::now();
        return Ok(now.book.clone());
    }
    let book = Arc::new(Mutex::new(Book::new(path)?));
    if let Some(file) = file {
        let first = kept.is_none();
        *kept = Some(Kept {
            file,
            book: book.clone(),
            last_used: Instant::now(),
        });
        if first {
            std::thread::spawn(forget_when_idle);
        }
    }
    Ok(book)
}

/// Lets go of the kept text once a minute has passed without a search; the thread ends with it.
fn forget_when_idle() {
    loop {
        std::thread::sleep(KEEP / 4);
        let mut kept = KEPT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if kept
            .as_ref()
            .is_none_or(|now| now.last_used.elapsed() >= KEEP)
        {
            *kept = None;
            return;
        }
    }
}

/// Every place in the book at `path` where `query` is written, in reading order, up to `limit`. When it is written nowhere (and is
/// long enough for a typo to be told from another word) the nearest words are given instead, marked `similar`.
pub fn search(path: &Path, query: &str, limit: usize) -> anyhow::Result<Vec<Hit>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let book = book_at(path)?;
    let mut book = book.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let exact = if query.contains('\0') {
        book.exact_each(query, limit)?
    } else {
        book.exact(query, limit)?
    };
    if !exact.is_empty() || query.chars().count() < 4 {
        return Ok(exact);
    }
    book.similar(query, limit)
}

/// The finds in one chapter (for the tests).
#[cfg(test)]
pub fn in_chapter(chapter: &Chapter, index: usize, query: &str, similar: bool) -> Vec<Hit> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let mut text = Text::new();
    text.add(pieces_of(chapter, index));
    if similar {
        return near(&mut text, query, usize::MAX);
    }
    let needle: String = query.chars().map(fold).collect();
    let needle_chars = needle.chars().count();
    text.pieces
        .iter()
        .flat_map(|piece| hits_of(piece, &exact_in(piece, &needle, needle_chars), false))
        .collect()
}

/// The words around a find in plain text, about a line's worth, with … where it is cut.
fn ascii_snippet(text: &str, at: usize, length: usize) -> String {
    let from = at.saturating_sub(32);
    let to = (at + length + 48).min(text.len());
    format!(
        "{}{}{}",
        if from > 0 { "…" } else { "" },
        text[from..to].trim(),
        if to < text.len() { "…" } else { "" }
    )
}

/// The words around a find, about a line's worth, with … where it is cut.
fn snippet(chars: &[char], at: usize, length: usize) -> String {
    let from = at.saturating_sub(32);
    let to = (at + length + 48).min(chars.len());
    let text: String = chars[from..to]
        .iter()
        .map(|c| if *c == '\u{2028}' { ' ' } else { *c })
        .collect();
    format!(
        "{}{}{}",
        if from > 0 { "…" } else { "" },
        text.trim(),
        if to < chars.len() { "…" } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{Align, Block, Look, Run};

    fn chapter(texts: &[&str]) -> Chapter {
        let mut start = 0;
        let blocks = texts
            .iter()
            .map(|text| {
                let block = Block {
                    start,
                    kind: Kind::Text(vec![Run {
                        text: text.to_string(),
                        look: Look {
                            bold: false,
                            italic: false,
                            underline: false,
                            strike: false,
                            small_caps: false,
                            mono: false,
                            shift: 0,
                            size: 1.0,
                            family: None,
                            link: None,
                        },
                    }]),
                    heading: 0,
                    align: Align::Start,
                    left: 0.0,
                    first_line: 0.0,
                    space_before: 0.0,
                    page_break_before: false,
                };
                start += text.encode_utf16().count() as u32 + 1;
                block
            })
            .collect();
        Chapter {
            blocks,
            anchors: Vec::new(),
            fonts: Vec::new(),
            vertical: false,
        }
    }

    #[test]
    fn exact_finds_report_where_and_how_long_in_utf16_units() {
        let found = in_chapter(
            &chapter(&["😀 Hello World", "say hello again"]),
            3,
            "HELLO",
            false,
        );
        assert_eq!(found.len(), 2);
        // The emoji is two units, then a space.
        assert_eq!(
            (found[0].chapter, found[0].offset, found[0].length),
            (3, 3, 5)
        );
        assert_eq!(found[1].offset, 15 + 4);
        assert!(!found[0].similar);
    }

    #[test]
    fn near_finds_a_misspelt_word_but_not_a_word_that_merely_holds_its_letters() {
        let page = chapter(&[
            "He walked to Pemberley at last, and the tailor stayed in Taxonomical Hall.",
        ]);
        let found = in_chapter(&page, 0, "Pemberly", true);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].offset, found[0].length), (13, 9));
        assert!(found[0].similar);
        // "tail" is inside "tailor" and in order inside "Taxonomical": neither is near it.
        assert!(in_chapter(&page, 0, "tail", true).is_empty());
        // Two words are matched as two words.
        let found = in_chapter(
            &chapter(&["it was a dark and stormy night"]),
            0,
            "dark and stomy",
            true,
        );
        assert_eq!((found.len(), found[0].offset, found[0].length), (1, 9, 15));
    }
}
