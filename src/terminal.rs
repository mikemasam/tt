use std::io::{self, Write};
use std::process::{Command, Stdio};

fn stty(args: &[&str]) -> io::Result<String> {
    let out = Command::new("stty")
        .args(args)
        .stdin(Stdio::inherit())
        .output()?;
    if !out.status.success() {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

pub struct Terminal(String);

impl Terminal {
    pub fn enter() -> io::Result<Self> {
        let terminal = Self(stty(&["-g"])?);
        stty(&["raw", "-echo", "min", "0", "time", "1"])?;
        write!(io::stdout(), "\x1b[?1049h\x1b[?25l\x1b[?7l")?;
        Ok(terminal)
    }

    pub fn size(&self) -> (usize, usize) {
        let size = stty(&["size"]).unwrap_or_default();
        let mut parts = size.split_whitespace();
        let mut dimension = |fallback| {
            parts
                .next()
                .and_then(|n| n.parse().ok())
                .filter(|&n| n > 0)
                .unwrap_or(fallback)
        };
        (dimension(24), dimension(80))
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = stty(&[&self.0]);
        let _ = write!(io::stdout(), "\x1b[0m\x1b[?25h\x1b[?7h\x1b[?1049l");
        let _ = io::stdout().flush();
    }
}

#[derive(Debug, PartialEq)]
pub enum Key {
    Text(char),
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Delete,
    Escape,
    Unknown,
    Timeout,
}

pub fn key(input: &mut impl io::BufRead) -> io::Result<Key> {
    // VTIME lets a lone Escape expire without consuming the next command.
    let mut bytes = [0; 4];
    if input.read(&mut bytes[..1])? == 0 {
        return Ok(Key::Timeout);
    }
    if bytes[0] == 27 {
        if !matches!(input.fill_buf()?.first(), Some(b'[' | b'O')) {
            return Ok(Key::Escape);
        }
        input.consume(1);
        let mut parameter = 0;
        while input.read(&mut bytes[..1])? != 0 {
            return Ok(match bytes[0] {
                b'0'..=b'9' => {
                    parameter = bytes[0];
                    continue;
                }
                0x20..=0x3f => continue,
                b'H' => Key::Home,
                b'F' => Key::End,
                b'~' if parameter == b'3' => Key::Delete,
                b'~' if matches!(parameter, b'1' | b'7') => Key::Home,
                b'~' if matches!(parameter, b'4' | b'8') => Key::End,
                b'A' => Key::Up,
                b'B' => Key::Down,
                b'C' => Key::Right,
                b'D' => Key::Left,
                _ => Key::Unknown,
            });
        }
        return Ok(Key::Unknown);
    }
    let len = bytes[0].leading_ones().max(1) as usize;
    if len > 4 || input.read_exact(&mut bytes[1..len]).is_err() {
        return Ok(Key::Unknown);
    }
    Ok(std::str::from_utf8(&bytes[..len])
        .ok()
        .and_then(|s| s.chars().next())
        .map_or(Key::Unknown, Key::Text))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arrows_text_and_escape() {
        use Key::*;
        let mut input = "\x1b[A\x1b[B\x1bOC\x1b[Dé\x1bq\x1b".as_bytes();
        for expected in [Up, Down, Right, Left, Text('é'), Escape, Text('q'), Escape] {
            assert_eq!(key(&mut input).unwrap(), expected);
        }
    }
}
