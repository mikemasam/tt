use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

const RELEASE: &str = "https://api.github.com/repos/mikemasam/tt/releases/latest";
const DOWNLOAD: &str = "https://github.com/mikemasam/tt/releases/download";

fn error(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::Other, message.into())
}

fn version(tag: &str) -> io::Result<[u64; 3]> {
    let mut parts = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let mut numbers = [0; 3];
    for number in &mut numbers {
        let part = parts.next().unwrap_or_default();
        *number = part
            .parse()
            .map_err(|_| error("Expected a release tag like v1.2.3"))?;
        if number.to_string() != part {
            return Err(error("Invalid release tag"));
        }
    }
    if parts.next().is_some() {
        return Err(error("Invalid release tag"));
    }
    Ok(numbers)
}

fn curl(url: &str) -> Command {
    let mut cmd = Command::new("curl");
    cmd.args(["-q", "-fsSL", "--proto", "=https", "--max-time", "120", url]);
    cmd
}

fn latest(asset: &str) -> io::Result<(String, String)> {
    let response = curl(RELEASE)
        .output()
        .map_err(|e| error(format!("curl: {e}")))?;
    if !response.status.success() {
        return Err(error("Cannot fetch the latest GitHub release. Check that a release is published and accessible."));
    }
    let mut jq = Command::new("jq")
        .args([
            "-er",
            "--arg",
            "name",
            asset,
            r#".tag_name, (first(.assets[] | select(.name == $name) | .digest) // "-")"#,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| error(format!("jq: {e}")))?;
    let written = jq.stdin.take().unwrap().write_all(&response.stdout);
    let result = jq.wait_with_output()?;
    written?;
    if !result.status.success() {
        return Err(error("Invalid GitHub release data"));
    }
    let text = String::from_utf8(result.stdout).map_err(|_| error("Invalid release data"))?;
    let mut lines = text.lines();
    match (lines.next(), lines.next(), lines.next()) {
        (Some(tag), Some(digest), None) => Ok((tag.to_owned(), digest.to_owned())),
        _ => Err(error("Invalid GitHub release data")),
    }
}

pub fn run() -> io::Result<()> {
    let asset = format!("tt-linux-{}", env::consts::ARCH);
    let (tag, digest) = latest(&asset)?;
    let current = env!("CARGO_PKG_VERSION");
    if version(&tag)? <= version(current)? {
        println!("tt {current} is up to date.");
        return Ok(());
    }
    let expected = digest
        .strip_prefix("sha256:")
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| error(format!("No {asset} with a SHA-256 digest in release {tag}")))?;

    // Stage beside the running binary so the final rename is atomic.
    let exe = env::current_exe()?;
    let temp = exe.with_file_name(format!(".tt-update-{}", std::process::id()));
    let file = File::options().write(true).create_new(true).open(&temp)?;
    let install = || -> io::Result<()> {
        let url = format!("{DOWNLOAD}/{tag}/{asset}");
        if !curl(&url).stdout(file).status()?.success() {
            return Err(error("Download failed"));
        }
        let hash = Command::new("sha256sum")
            .stdin(File::open(&temp)?)
            .output()
            .map_err(|e| error(format!("sha256sum: {e}")))?;
        if !hash.status.success() || !hash.stdout.starts_with(expected.as_bytes()) {
            return Err(error("SHA-256 mismatch. Update cancelled."));
        }
        let mode = exe.metadata()?.permissions().mode() & 0o777;
        fs::set_permissions(&temp, fs::Permissions::from_mode(mode))?;
        // A correctly downloaded release may still be incompatible with this system.
        let probe = Command::new(&temp).arg("--version").output()?;
        let version = tag.trim_start_matches('v');
        if !probe.status.success() || probe.stdout != format!("tt {version}\n").as_bytes() {
            return Err(error("The downloaded binary failed its version check"));
        }
        fs::rename(&temp, &exe)
    };
    if let Err(e) = install() {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    println!("Updated tt {current} to {tag}.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_release_tags_numerically() {
        assert!(version("v0.10.0").unwrap() > version("0.9.9").unwrap());
        for tag in ["v1", "latest", "1.2.3-beta", "1.2.3/other", "1.2.3.4"] {
            assert!(version(tag).is_err());
        }
    }
}
