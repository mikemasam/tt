use crate::terminal::Key::{self, Text};
use std::path::Path;

pub struct Editor {
    text: Vec<char>,
    cursor: usize,
}

impl Editor {
    pub fn new(path: &Path) -> Result<Self, &'static str> {
        let path = path
            .to_str()
            .filter(|s| !s.contains(char::is_control))
            .ok_or("Cannot edit a path containing invalid UTF-8 or control characters")?;
        let text: Vec<char> = path.chars().collect();
        Ok(Self {
            cursor: text.len(),
            text,
        })
    }

    pub fn value(&self) -> String {
        self.text.iter().collect()
    }

    pub fn draw(&self, lines: &mut [String], cols: usize) {
        let rows = lines.len();
        let start = self.cursor.saturating_sub(cols.saturating_sub(14));
        let before: String = self.text[start..self.cursor].iter().collect();
        let after: String = self.text[self.cursor..].iter().collect();
        lines[rows - 2] = format!(" Rename  {before}\x1b[96m▏\x1b[0m{after}");
        lines[rows - 1] = " Enter save   Esc cancel   ← → move   Home/End   Ctrl+U clear".into();
    }

    pub fn input(&mut self, key: Key) {
        match key {
            Key::Left => self.cursor = self.cursor.saturating_sub(1),
            Key::Right => self.cursor = (self.cursor + 1).min(self.text.len()),
            Key::Home | Text('\x01') => self.cursor = 0,
            Key::End | Text('\x05') => self.cursor = self.text.len(),
            Text('\x15') => {
                self.text.clear();
                self.cursor = 0;
            }
            Text('\x7f' | '\x08') if self.cursor > 0 => {
                self.cursor -= 1;
                self.text.remove(self.cursor);
            }
            Key::Delete if self.cursor < self.text.len() => {
                self.text.remove(self.cursor);
            }
            Text(c) if !c.is_control() => {
                self.text.insert(self.cursor, c);
                self.cursor += 1;
            }
            _ => {}
        }
    }
}
