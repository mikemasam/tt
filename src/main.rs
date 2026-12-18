mod actions;
mod clipboard;
mod rename;
mod screen;
mod terminal;
mod update;
mod view;

use actions::{Prompt, Response};
use std::env;
use std::fs;
use std::io::{self, IsTerminal};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use terminal::Key::{self, Text};

struct Entry {
    path: PathBuf,
    directory: bool,
    parent: bool,
    metadata: Option<fs::Metadata>,
}

impl Entry {
    fn name(&self) -> &std::ffi::OsStr {
        if self.parent {
            std::ffi::OsStr::new("..")
        } else {
            self.path.file_name().unwrap()
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Column {
    Name,
    Size,
    Date,
}

struct Sort {
    column: Column,
    descending: bool,
}

impl Sort {
    fn select(&mut self, column: Column) {
        self.descending = if self.column == column {
            !self.descending
        } else {
            column != Column::Name
        };
        self.column = column;
    }

    fn apply(&self, entries: &mut [Entry]) {
        entries.sort_by(|a, b| {
            let order = match self.column {
                Column::Name => a.path.cmp(&b.path),
                Column::Size if !a.directory && !b.directory => a
                    .metadata
                    .as_ref()
                    .map(fs::Metadata::len)
                    .cmp(&b.metadata.as_ref().map(fs::Metadata::len)),
                Column::Size => std::cmp::Ordering::Equal,
                Column::Date => {
                    let date = |e: &Entry| e.metadata.as_ref().and_then(|m| m.modified().ok());
                    date(a).cmp(&date(b))
                }
            };
            b.parent
                .cmp(&a.parent)
                .then_with(|| b.directory.cmp(&a.directory))
                .then(if self.descending {
                    order.reverse()
                } else {
                    order
                })
                .then_with(|| a.path.cmp(&b.path))
        });
    }
}

fn list(path: &Path, hidden: bool) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    if let Some(parent) = path.parent() {
        entries.push(Entry {
            path: parent.to_owned(),
            directory: true,
            parent: true,
            metadata: None,
        });
    }
    for item in fs::read_dir(path)? {
        let item = item?;
        if hidden || !item.file_name().as_bytes().starts_with(b".") {
            let path = item.path();
            let metadata = fs::metadata(&path).ok();
            entries.push(Entry {
                parent: false,
                directory: metadata.as_ref().is_some_and(fs::Metadata::is_dir),
                metadata,
                path,
            });
        }
    }
    Ok(entries)
}

fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

#[derive(Default)]
struct Filter {
    query: String,
    previous: Option<(String, usize)>,
}

impl Filter {
    fn visible<'a>(&self, entries: &'a [Entry]) -> Vec<&'a Entry> {
        let needle = self.query.to_lowercase();
        entries
            .iter()
            .filter(|entry| {
                needle.is_empty()
                    || entry
                        .name()
                        .to_string_lossy()
                        .to_lowercase()
                        .contains(&needle)
            })
            .collect()
    }
}

fn main() -> io::Result<()> {
    let directory = env::args_os().nth(1).unwrap_or_else(|| ".".into());
    let reinstall = directory == "--upgrade";
    if directory == "--update" || reinstall {
        if let Err(e) = update::run(reinstall) {
            eprintln!("tt: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if directory == "--version" {
        println!("tt {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if directory == "--help" || directory == "-h" {
        print!("{}", include_str!("help.txt"));
        return Ok(());
    }

    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Run tt in a terminal",
        ));
    }
    let mut path = fs::canonicalize(directory)?;
    let mut hidden = false;
    let mut entries = list(&path, hidden)?;
    let mut sort = Sort {
        column: Column::Name,
        descending: false,
    };
    sort.apply(&mut entries);
    let mut filter = Filter::default();
    let mut visible = filter.visible(&entries);
    let mut openers: Vec<Child> = Vec::new();
    let mut prompt: Option<Prompt> = None;
    let mut pending_g = false;
    let mut selected = 0usize;
    let mut top = 0;
    let mut screen = screen::Screen::default();
    let mut message = String::new();
    let term = terminal::Terminal::enter()?;
    let mut out = io::stdout().lock();
    let mut input = io::stdin().lock();

    'browse: loop {
        let size = term.size();
        let mut lines = view::render(
            size,
            &path,
            &visible,
            (selected, &mut top),
            &sort,
            (&filter, &message),
        );
        if let Some(action) = &prompt {
            if size.0 < 5 || size.1 < 24 {
                prompt = None;
                lines[0] = "Action cancelled".into();
            } else {
                action.draw(&mut lines, size.1, &visible[selected].path);
            }
        }
        screen.present(&mut out, size.1, lines)?;
        message.clear();

        // Reap launchers without blocking navigation while a viewer is open.
        let key = loop {
            openers.retain_mut(|child| match child.try_wait() {
                Ok(None) => true,
                Ok(Some(status)) if status.success() => false,
                _ => {
                    message =
                        "xdg-open failed. Check the default application for this file.".into();
                    false
                }
            });
            if !message.is_empty() {
                continue 'browse;
            }
            let key = terminal::key(&mut input)?;
            if key != Key::Timeout {
                break key;
            }
        };
        if key == Text('\x03') {
            return Ok(());
        }
        if filter.previous.is_some() {
            match key {
                Key::Escape => {
                    (filter.query, selected) = filter.previous.take().unwrap();
                }
                Text('\r' | '\n') => {
                    filter.previous = None;
                    continue;
                }
                Text('\x7f' | '\x08') => {
                    filter.query.pop();
                    selected = 0;
                }
                Text('\x15') => {
                    filter.query.clear();
                    selected = 0;
                }
                Text(c) if !c.is_control() => {
                    filter.query.push(c);
                    selected = 0;
                }
                _ => continue,
            }
            visible = filter.visible(&entries);
            continue;
        }
        let second_g = std::mem::replace(&mut pending_g, false);
        let current = visible.get(selected);
        let mut fallback_index = 0;
        let destination;
        let (next, show_hidden, focus) = if let Some(action) = &mut prompt {
            let source = &visible[selected].path;
            let result = match action.input(key) {
                Response::Editing => continue,
                Response::Cancel => {
                    prompt = None;
                    continue;
                }
                Response::Delete => actions::delete(source).map(|_| None),
                Response::Rename(input) => {
                    if input.as_os_str().is_empty() {
                        prompt = None;
                        message = "Rename cancelled: empty path".into();
                        continue;
                    }
                    destination = path.join(input);
                    if destination == *source {
                        prompt = None;
                        continue;
                    }
                    actions::rename(source, &destination).map(|_| Some(&destination))
                }
            };
            prompt = None;
            match result {
                Ok(focus) => {
                    fallback_index = selected;
                    message = if focus.is_some() {
                        "Renamed".into()
                    } else {
                        "Deleted".into()
                    };
                    (path.as_path(), hidden, focus)
                }
                Err(e) => {
                    message = e.to_string();
                    continue;
                }
            }
        } else {
            match key {
                Text('d' | 'r') => {
                    let Some(entry) = current else {
                        message = "Nothing selected".into();
                        continue;
                    };
                    if entry.parent {
                        message = "Cannot modify the parent entry".into();
                        continue;
                    }
                    if key == Text('d') {
                        prompt = Some(Prompt::Delete);
                    } else {
                        match Prompt::rename(&entry.path) {
                            Ok(editor) => prompt = Some(editor),
                            Err(e) => message = e.into(),
                        }
                    }
                    continue;
                }
                Text('q') => return Ok(()),
                Text(key @ ('y' | 'Y')) => {
                    let Some(entry) = current else {
                        message = "Nothing selected".into();
                        continue;
                    };
                    let value = if key == 'Y' {
                        entry.path.as_os_str()
                    } else {
                        entry.name()
                    };
                    message = match clipboard::copy(&mut out, value.as_bytes()) {
                        Ok(status) => format!("{status}  {}", value.to_string_lossy()),
                        Err(error) => format!("Copy failed  {error}"),
                    };
                    continue;
                }
                Text('/') => {
                    filter.previous = Some((filter.query.clone(), selected));
                    continue;
                }
                Key::Escape if !filter.query.is_empty() => {
                    filter.query.clear();
                    let focus = current.copied();
                    visible = filter.visible(&entries);
                    selected = visible
                        .iter()
                        .position(|e| Some(&e.path) == focus.map(|f| &f.path))
                        .unwrap_or(0);
                    continue;
                }
                Text('g') if !second_g => {
                    pending_g = true;
                    continue;
                }
                Text('g' | 'G') => {
                    // Clamp to the new listing after refreshing and filtering.
                    if key == Text('G') {
                        fallback_index = usize::MAX;
                    }
                    (path.as_path(), hidden, None)
                }
                Text(key @ ('n' | 's' | 'D')) => {
                    let focus = current.map(|e| e.path.clone());
                    sort.select(match key {
                        's' => Column::Size,
                        'D' => Column::Date,
                        _ => Column::Name,
                    });
                    sort.apply(&mut entries);
                    visible = filter.visible(&entries);
                    selected = visible
                        .iter()
                        .position(|e| Some(&e.path) == focus.as_ref())
                        .unwrap_or(0);
                    continue;
                }
                Text(direction @ ('\x04' | '\x15')) => {
                    let step = (view::list_height(size.0) / 2).max(1);
                    if direction == '\x04' {
                        selected = (selected + step).min(visible.len().saturating_sub(1));
                        top += step;
                    } else {
                        selected = selected.saturating_sub(step);
                        top = top.saturating_sub(step);
                    }
                    continue;
                }
                Key::Down | Text('j') => {
                    selected = (selected + 1).min(visible.len().saturating_sub(1));
                    continue;
                }
                Key::Up | Text('k') => {
                    selected = selected.saturating_sub(1);
                    continue;
                }
                Text(key @ ('.' | 'R')) => (
                    path.as_path(),
                    hidden ^ (key == '.'),
                    current.map(|e| &e.path),
                ),
                Key::Left | Text('h' | '\x7f' | '\x08') => {
                    (path.parent().unwrap_or(&path), hidden, Some(&path))
                }
                Key::Right | Text('\r' | '\n' | 'l') => {
                    let Some(entry) = current else { continue };
                    if !entry.directory && matches!(key, Text('\r' | '\n')) {
                        match Command::new("xdg-open")
                            .arg(&entry.path)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn()
                        {
                            Ok(child) => {
                                openers.push(child);
                                message = format!("Opening {}", entry.path.display());
                            }
                            Err(e) => message = format!("Cannot start xdg-open  {e}"),
                        }
                        continue;
                    }
                    if !entry.directory {
                        message = match fs::metadata(&entry.path) {
                            Ok(meta) => format!("{} bytes", meta.len()),
                            Err(e) => e.to_string(),
                        };
                        continue;
                    }
                    (entry.path.as_path(), hidden, entry.parent.then_some(&path))
                }
                _ => continue,
            }
        };

        match list(next, show_hidden) {
            Ok(mut items) => {
                sort.apply(&mut items);
                if next != path {
                    filter.query.clear();
                }
                let new_focus = focus.cloned();
                path = next.to_owned();
                hidden = show_hidden;
                entries = items;
                visible = filter.visible(&entries);
                selected = visible
                    .iter()
                    .position(|e| Some(&e.path) == new_focus.as_ref())
                    .unwrap_or_else(|| fallback_index.min(visible.len().saturating_sub(1)));
            }
            Err(e) => message = e.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_stays_first_and_filters_by_display_name() {
        let path = std::env::current_dir().unwrap();
        let mut entries = list(&path, false).unwrap();
        for column in [Column::Name, Column::Size, Column::Date] {
            for descending in [true, false] {
                Sort { column, descending }.apply(&mut entries);
                assert!(entries[0].parent);
                assert_eq!(entries[0].name(), "..");
                assert_eq!(entries[0].path, path.parent().unwrap());
            }
        }
        let filter = Filter {
            query: "cargo".into(),
            ..Filter::default()
        };
        assert!(filter.visible(&entries).iter().all(|e| !e.parent));
    }

    #[test]
    fn escapes_terminal_controls() {
        assert_eq!(clean("a\x1b[2J\nb"), "a?[2J?b");
    }
}
