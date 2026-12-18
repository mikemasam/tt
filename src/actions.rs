use crate::rename::Editor;
use crate::terminal::Key::{self, Text};
use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub enum Prompt {
    Delete,
    Rename(Editor),
}

pub enum Response {
    Editing,
    Cancel,
    Delete,
    Rename(PathBuf),
}

impl Prompt {
    pub fn rename(path: &Path) -> Result<Self, &'static str> {
        Editor::new(path).map(Self::Rename)
    }

    pub fn draw(&self, lines: &mut [String], cols: usize, path: &Path) {
        let rows = lines.len();
        match self {
            Self::Delete => {
                let name = path.file_name().unwrap().to_string_lossy();
                lines[rows - 2] = format!("\x1b[91m Delete permanently? {}", crate::clean(&name));
                lines[rows - 1] = " y confirm   Any other key cancels".into();
            }
            Self::Rename(editor) => editor.draw(lines, cols),
        }
    }

    pub fn input(&mut self, key: Key) -> Response {
        let Self::Rename(editor) = self else {
            return if key == Text('y') {
                Response::Delete
            } else {
                Response::Cancel
            };
        };
        match key {
            Key::Escape => Response::Cancel,
            Text('\r' | '\n') => Response::Rename(editor.value().into()),
            _ => {
                editor.input(key);
                Response::Editing
            }
        }
    }
}

pub fn delete(path: &Path) -> io::Result<()> {
    // Never follow a directory symlink or recursively remove its contents.
    if path.symlink_metadata()?.is_dir() {
        fs::remove_dir(path)
    } else {
        fs::remove_file(path)
    }
}

pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    // Linux renameat2 rejects collisions atomically, including dangling symlinks.
    use std::os::raw::{c_char, c_int, c_uint};
    extern "C" {
        fn renameat2(
            old_fd: c_int,
            old: *const c_char,
            new_fd: c_int,
            new: *const c_char,
            flags: c_uint,
        ) -> c_int;
    }
    const AT_FDCWD: c_int = -100;
    const RENAME_NOREPLACE: c_uint = 1;
    let old = CString::new(from.as_os_str().as_bytes())?;
    let new = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: Both NUL-terminated path buffers live through the call.
    let result = unsafe {
        renameat2(
            AT_FDCWD,
            old.as_ptr(),
            AT_FDCWD,
            new.as_ptr(),
            RENAME_NOREPLACE,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lowercase_y_deletes() {
        for key in [Text('\r'), Text('n'), Text('Y'), Key::Escape] {
            assert!(matches!(Prompt::Delete.input(key), Response::Cancel));
        }
        assert!(matches!(Prompt::Delete.input(Text('y')), Response::Delete));
    }

    #[test]
    fn edit_directory_and_filename() {
        let mut prompt = Prompt::rename(Path::new("/a/café")).unwrap();
        for key in [
            Key::Home,
            Key::Right,
            Key::Delete,
            Text('b'),
            Key::End,
            Text('\x7f'),
            Text('e'),
        ] {
            prompt.input(key);
        }
        assert!(
            matches!(prompt.input(Text('\r')), Response::Rename(p) if p == Path::new("/b/cafe"))
        );
    }

    #[test]
    fn rename_types_immediately_and_escape_cancels() {
        let mut prompt = Prompt::rename(Path::new("/tmp/file")).unwrap();
        for c in "cwdd.txt".chars() {
            prompt.input(Text(c));
        }
        assert!(
            matches!(prompt.input(Text('\r')), Response::Rename(p) if p == Path::new("/tmp/filecwdd.txt"))
        );
        prompt.input(Text('\x15'));
        prompt.input(Text('x'));
        assert!(matches!(prompt.input(Key::Escape), Response::Cancel));
    }

    #[test]
    fn protects_existing_files_and_symlink_targets() {
        let dir = std::env::temp_dir().join(format!("tt-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let original = dir.join("original");
        let link = dir.join("link");
        fs::write(&original, "keep").unwrap();
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert!(delete(&dir).is_err());
        assert_eq!(
            rename(&original, &link).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        delete(&link).unwrap();
        assert_eq!(fs::read_to_string(&original).unwrap(), "keep");
        rename(&original, &link).unwrap();
        delete(&link).unwrap();
        delete(&dir).unwrap();
    }
}
