use std::fmt::Write as _;
use std::io::{self, Write};

#[derive(Default)]
pub struct Screen {
    previous: Vec<String>,
    width: usize,
}

impl Screen {
    pub fn present(
        &mut self,
        out: &mut impl Write,
        width: usize,
        lines: Vec<String>,
    ) -> io::Result<()> {
        let resized = self.width != width || self.previous.len() != lines.len();
        let mut changes = String::new();
        for (index, line) in lines.iter().enumerate() {
            if resized || self.previous[index] != *line {
                // Overwrite first, then erase any leftover text from the old row.
                write!(changes, "\x1b[{};1H{line}\x1b[0m\x1b[K", index + 1).unwrap();
            }
        }
        out.write_all(changes.as_bytes())?;
        out.flush()?;
        self.width = width;
        self.previous = lines;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_unchanged_rows_and_erases_removed_text() {
        let mut screen = Screen::default();
        let mut out = Vec::new();
        let lines = vec!["header".to_owned(), "file".to_owned()];
        screen.present(&mut out, 80, lines.clone()).unwrap();
        out.clear();
        screen.present(&mut out, 80, lines.clone()).unwrap();
        assert!(out.is_empty());
        screen
            .present(&mut out, 80, vec!["header".into(), String::new()])
            .unwrap();
        assert_eq!(out, b"\x1b[2;1H\x1b[0m\x1b[K");
        out.clear();
        screen.present(&mut out, 60, lines).unwrap();
        assert!(out.starts_with(b"\x1b[1;1Hheader"));
    }
}
