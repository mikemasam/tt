use super::{clean, Column, Entry, Sort};
use std::fmt::Write;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

fn size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    for unit in ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"] {
        value /= 1024.;
        if value < 1024. {
            return format!("{value:.1} {unit}");
        }
    }
    unreachable!()
}

// Gregorian 400-year cycles starting in March (civil_from_days, Howard Hinnant).
fn date(seconds: i64) -> String {
    let days = seconds.div_euclid(86400) + 719468;
    let era = days.div_euclid(146097);
    let day = days.rem_euclid(146097);
    let year = (day - day / 1460 + day / 36524 - day / 146096) / 365;
    let ordinal = day - (365 * year + year / 4 - year / 100);
    let month = (5 * ordinal + 2) / 153;
    let day = ordinal - (153 * month + 2) / 5 + 1;
    let year = year + era * 400 + i64::from(month >= 10);
    let month = (month + 2) % 12 + 1;
    let minutes = seconds.rem_euclid(86400) / 60;
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        minutes / 60,
        minutes % 60
    )
}

fn permissions(mode: u32) -> String {
    "rwxrwxrwx"
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let set = mode & (256 >> i) != 0;
            match i {
                2 | 5 if mode & (if i == 2 { 0o4000 } else { 0o2000 }) != 0 => {
                    if set {
                        's'
                    } else {
                        'S'
                    }
                }
                8 if mode & 0o1000 != 0 => {
                    if set {
                        't'
                    } else {
                        'T'
                    }
                }
                _ if set => c,
                _ => '-',
            }
        })
        .collect()
}

pub fn list_height(rows: usize) -> usize {
    rows.saturating_sub(4).max(1)
}

fn scroll_start(top: usize, selected: usize, count: usize, height: usize) -> usize {
    // Move only when the cursor crosses an edge, keeping the last screen full.
    top.min(selected)
        .max(selected.saturating_sub(height - 1))
        .min(count.saturating_sub(height))
}

struct Columns {
    name: usize,
    size: usize,
    date: usize,
    permissions: usize,
}

impl Columns {
    fn new(width: usize) -> Self {
        let size = if width >= 24 { 13 } else { 0 };
        let date = if width >= 48 {
            19
        } else if width >= 36 {
            13
        } else {
            0
        };
        let permissions = if width >= 72 { 12 } else { 0 };
        let name = width - size - date - permissions;
        Self {
            name,
            size,
            date,
            permissions,
        }
    }

    fn header(&self, sort: &Sort) -> String {
        let label = |column, text: &str| {
            if sort.column == column {
                format!("{text} {}", arrow(sort))
            } else {
                text.to_owned()
            }
        };
        let mut line = format!(
            "\x1b[1;97;44m  {:<width$}",
            label(Column::Name, "Name"),
            width = self.name - 2
        );
        if self.size > 0 {
            write!(line, "{:>11}  ", label(Column::Size, "Size")).unwrap();
        }
        if self.date > 0 {
            let title = if self.date == 19 {
                "Modified UTC"
            } else {
                "Date UTC"
            };
            write!(
                line,
                "{:<width$}",
                label(Column::Date, title),
                width = self.date
            )
            .unwrap();
        }
        if self.permissions > 0 {
            line.push_str("Permissions ");
        }
        line
    }

    fn entry(&self, entry: &Entry, picked: bool) -> String {
        let meta = entry.metadata.as_ref();
        let suffix = if entry.parent {
            ""
        } else if entry.directory {
            "/"
        } else if meta.is_none() {
            "\x1b[31m?"
        } else if meta.is_some_and(|m| m.mode() & 0o111 != 0) {
            "\x1b[32m*"
        } else {
            ""
        };
        let name = clean(&entry.name().to_string_lossy());
        let tint = if entry.directory {
            "\x1b[38;5;109m"
        } else {
            ""
        };
        let mark = if picked {
            "\x1b[1;36m› \x1b[39m"
        } else {
            "  "
        };
        let mut line = format!("{mark}{tint}{name}{suffix}\x1b[0m");
        if self.size == 0 || entry.parent {
            return line;
        }

        // Clear the previous name's tail before jumping to the size column.
        line.push_str("\x1b[K");
        let bytes = if entry.directory {
            "—".into()
        } else {
            meta.map(|m| size(m.len())).unwrap_or_else(|| "?".into())
        };
        let color = |code| if picked { "" } else { code };
        write!(
            line,
            "\x1b[{}G{}{bytes:>11}  ",
            self.name + 1,
            color("\x1b[93m")
        )
        .unwrap();
        if self.date > 0 {
            let stamp = meta.map(|m| date(m.mtime())).unwrap_or_else(|| "?".into());
            write!(
                line,
                "{}{stamp:<width$.precision$}",
                color("\x1b[94m"),
                width = self.date,
                precision = self.date - 3
            )
            .unwrap();
        }
        if self.permissions > 0 {
            let mode = meta
                .map(|m| permissions(m.mode()))
                .unwrap_or_else(|| "?".into());
            write!(line, "{}{mode}", color("\x1b[90m")).unwrap();
        }
        line
    }
}

fn arrow(sort: &Sort) -> &'static str {
    if sort.descending {
        "↓"
    } else {
        "↑"
    }
}

fn footer(
    filter: &super::Filter,
    message: &str,
    sort: &Sort,
    selected: usize,
    count: usize,
) -> (String, String) {
    if filter.previous.is_some() {
        let matches = if count == 1 { "match" } else { "matches" };
        return (
            format!("\x1b[96m /{}▏\x1b[0m  {count} {matches}", filter.query),
            " Enter apply   Esc cancel   Ctrl+U clear".into(),
        );
    }
    let status = if message.is_empty() {
        let active = match sort.column {
            Column::Name => "Name",
            Column::Size => "Size",
            Column::Date => "Date",
        };
        let position = (selected + 1).min(count);
        format!("\x1b[1;96m {active} {}\x1b[0m   {position}/{count}   \x1b[90mn name  s size  D date  ·  d delete  r rename  R reload",arrow(sort))
    } else {
        format!("\x1b[93m {}", clean(message))
    };
    let help = if filter.query.is_empty() {
        "/ filter   gg top   G bottom   ↑↓ move   Enter open   ← up   . hidden   q quit".to_owned()
    } else {
        format!("/{}   Esc clear   gg top   G bottom   q quit", filter.query)
    };
    (status, format!("\x1b[1;37m {help}"))
}

pub fn render(
    (rows, cols): (usize, usize),
    path: &Path,
    entries: &[&Entry],
    (selected, top): (usize, &mut usize),
    sort: &Sort,
    (filter, message): (&super::Filter, &str),
) -> Vec<String> {
    let mut lines = vec![String::new(); rows];
    lines[0] = format!(
        "\x1b[1;30;46m tt \x1b[0;1;96m  {}",
        clean(&path.to_string_lossy())
    );
    if rows < 5 || cols < 3 {
        return lines;
    }
    let columns = Columns::new(cols);
    lines[1] = columns.header(sort);
    let height = list_height(rows);
    *top = scroll_start(*top, selected, entries.len(), height);
    if entries.is_empty() {
        let text = if filter.query.is_empty() {
            "(empty)"
        } else {
            "No matches"
        };
        lines[2] = format!("  \x1b[90m{text}");
    }
    for (offset, entry) in entries.iter().skip(*top).take(height).enumerate() {
        lines[offset + 2] = columns.entry(entry, *top + offset == selected);
    }
    (lines[rows - 2], lines[rows - 1]) = footer(filter, message, sort, selected, entries.len());
    lines
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scrolls_one_row_at_a_time() {
        let mut top = 0;
        for (cursor, expected) in [
            (3, 0),
            (4, 1),
            (5, 2),
            (4, 2),
            (2, 2),
            (1, 1),
            (19, 16),
            (0, 0),
        ] {
            top = scroll_start(top, cursor, 20, 4);
            assert_eq!(top, expected);
        }
    }

    #[test]
    fn adjusts_after_resize_or_filter() {
        assert_eq!(scroll_start(16, 19, 20, 8), 12);
        assert_eq!(scroll_start(12, 19, 20, 1), 19);
        assert_eq!(scroll_start(12, 2, 3, 4), 0);
        assert_eq!(scroll_start(12, 0, 0, 4), 0);
    }

    #[test]
    fn clears_old_name_before_moving_to_size_column() {
        let entry = Entry {
            path: "short.pdf".into(),
            directory: false,
            parent: false,
            metadata: None,
        };
        let row = Columns::new(96).entry(&entry, false);
        let (_, tail) = row.split_once("short.pdf").unwrap();
        assert!(tail.contains("\x1b[K\x1b[53G"));
    }

    #[test]
    fn formats_metadata() {
        assert_eq!(date(-1), "1969-12-31 23:59");
        assert_eq!(date(951782400), "2000-02-29 00:00");
        assert_eq!(size(1536), "1.5 KiB");
        assert_eq!(permissions(0o4755), "rwsr-xr-x");
    }
}
