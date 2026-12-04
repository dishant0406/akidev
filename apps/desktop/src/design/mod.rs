//! The design system: tokens first, then the few components every screen shares.

pub mod button;
pub mod state;
pub mod toggle;
pub mod tokens;

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    /// Colours belong in tokens.rs. This many literals are still left in the music screens and
    /// watch.rs. The number may go down, never up.
    const COLOUR_LITERALS_LEFT: usize = 25;

    /// A hex number with six digits (0x464646), or a rgb/hsl call.
    fn has_colour(line: &str) -> bool {
        let hex = line.match_indices("0x").any(|(i, _)| {
            line[i + 2..]
                .chars()
                .take(6)
                .filter(|c| c.is_ascii_hexdigit())
                .count()
                == 6
        });
        hex || ["rgb(", "rgba(", "hsl(", "hsla("]
            .iter()
            .any(|f| line.contains(f))
    }

    fn count(dir: &Path) -> usize {
        let mut total = 0;
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                total += count(&path);
            } else if path.extension().is_some_and(|e| e == "rs")
                && !path.ends_with("design/tokens.rs")
                && !path.ends_with("design/mod.rs")
            {
                let text = fs::read_to_string(&path).unwrap();
                total += text.lines().filter(|l| has_colour(l)).count();
            }
        }
        total
    }

    #[test]
    fn colours_come_from_tokens() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let found = count(&src);
        assert!(
            found <= COLOUR_LITERALS_LEFT,
            "{found} colour literals outside tokens.rs, cap is {COLOUR_LITERALS_LEFT}"
        );
    }
}
