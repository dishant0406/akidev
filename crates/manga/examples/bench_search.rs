//! FROZEN benchmark for whole-book search. Same books, same queries, same calls before and after.
//! usage: bench_search <golden-out-or-check-file> <mode: write|check> <book.epub>...
use akidev_manga::book::{self, Kind};
use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn words_of(path: &Path) -> Vec<String> {
    let mut b = book::open(path).unwrap();
    let mut set = BTreeSet::new();
    for i in 0..b.chapters() {
        let Ok(ch) = b.chapter(i) else { continue };
        for blk in &ch.blocks {
            if let Kind::Text(runs) = &blk.kind {
                let t: String = runs.iter().map(|r| r.text.as_str()).collect();
                for w in t.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 4) {
                    set.insert(w.to_string());
                }
            }
        }
    }
    set.into_iter().collect()
}

/// Deterministic queries from the book itself: every 25th vocabulary word as is (exact), plus typo versions (fuzzy), plus fixed phrases.
fn queries(path: &Path) -> Vec<String> {
    let v = words_of(path);
    let mut q: Vec<String> = ["rabbit", "the", "Alice", "queen of hearts", "Cheshire cat", "croquet", "zzzyx", "Pemberly", "Cheshir cat", "Wonderlnd", "the Mock Turtle", "tea-party", "o", "hatter's"]
        .iter().map(|s| s.to_string()).collect();
    for (i, w) in v.iter().enumerate() {
        if i % 25 == 0 {
            q.push(w.clone());
        }
        if i % 40 == 7 {
            let mut c: Vec<char> = w.chars().collect();
            let n = c.len();
            match i % 3 { 0 => { c.remove(n / 2); } 1 => { c.swap(1, 2); } _ => { c.insert(n / 2, 'x'); } }
            q.push(c.into_iter().collect());
        }
    }
    q
}

const EDGE: [&str; 16] = ["CAFÉ", "café", "  rabbit  ", "xyq", "aa", "aaa", "ISTANBUL", "STRASSE", "straße", "ΣΊΣΥΦΟΣ", "日本", "😀 hello", "résumé", "pembrley", "dark and stomy", "x"];

fn timed_queries(name: &str) -> Vec<&'static str> {
    if name.starts_with("warpeace") {
        vec!["Natasha", "the", "Prince Andrew", "Napoleon", "zzzyx", "Natashha", "Kutuzoff", "Borodinoo", "Moscow", "count Rostov", "Pierre", "Bolkonsky"]
    } else if name.starts_with("alice") || name.starts_with("novel") {
        vec!["rabbit", "the", "queen of hearts", "Cheshire cat", "zzzyx", "Pemberly", "Cheshir cat", "Wonderlnd", "croquet", "the Mock Turtle", "tea-party", "hatter's"]
    } else {
        vec!["the", "hello", "zzzyx", "pembrley"]
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (golden, mode) = (PathBuf::from(&args[1]), args[2].clone());
    let mut dump = String::new();
    let mut dumps: Vec<(String, f64)> = Vec::new();
    for book_path in &args[3..] {
        let path = PathBuf::from(book_path);
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        // 1. timing FIRST, so the first call of the process is a true cold call for this book.
        //    Fixed rotation of distinct queries, limit 300, never the same query twice in a row.
        let timed = timed_queries(&name);
        let size = std::fs::metadata(&path).unwrap().len();
        let rounds = if size > 1_000_000 { 5 } else { 30 };
        let mut per: Vec<Vec<f64>> = vec![Vec::new(); timed.len()];
        for _ in 0..rounds {
            for (i, q) in timed.iter().enumerate() {
                let t = Instant::now();
                let h = book::search(&path, q, 300).unwrap();
                std::hint::black_box(&h);
                per[i].push(t.elapsed().as_secs_f64() * 1e3);
            }
        }
        println!("== {name} ({} KB)", size / 1024);
        println!("  COLD (very first call of the process, query {:?}): {:.3} ms", timed[0], per[0][0]);
        let mut meds = Vec::new();
        for (i, q) in timed.iter().enumerate() {
            let v = &mut per[i];
            let first = v[0];
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let med = v[v.len() / 2];
            meds.push(med);
            println!("  {q:<18} first-with-this-query {first:>9.3} ms   median {med:>9.3} ms   min {:>9.3} ms", v[0]);
        }
        let total: f64 = meds.iter().sum();
        println!("  sum of medians {total:.3} ms");
        dumps.push((name.clone(), total));
        // 2. correctness dump: many queries
        let qs = queries(&path);
        let stride = (qs.len() / 150).max(1);
        let mut all: Vec<String> = qs.into_iter().enumerate().filter(|(i, q)| i % stride == 0 || *i < 14 || q.len() < 3).map(|(_, q)| q).collect();
        all.extend(EDGE.iter().map(|s| s.to_string()));
        all.extend(timed.iter().map(|s| s.to_string()));
        for (n, q) in all.iter().enumerate() {
            let limits: &[usize] = if n < 40 { &[1, 5, 300, 5000] } else { &[300] };
            for &limit in limits {
                let hits = book::search(&path, q, limit).unwrap();
                dump.push_str(&format!("{name} {:?} {limit} => {} {:?}\n", q, hits.len(), hits));
            }
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    dump.hash(&mut h);
    println!("golden: {} bytes, hash {:016x}", dump.len(), h.finish());
    match mode.as_str() {
        "write" => std::fs::write(&golden, &dump).unwrap(),
        _ => {
            let want = std::fs::read_to_string(&golden).unwrap();
            if want == dump { println!("OUTPUT IDENTICAL to golden"); } else { println!("OUTPUT DIFFERS"); std::process::exit(1) }
        }
    }
}
