use std::env;
use std::io::{self, Write};
use std::process::{Command, Stdio};

fn run(program: &str, args: &[&str], data: &[u8], stdout: Stdio) -> io::Result<Vec<u8>> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(stdout)
        .stderr(Stdio::null())
        .spawn()?;
    let written = child.stdin.take().unwrap().write_all(data);
    let output = child.wait_with_output()?;
    written?;
    if !output.status.success() {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            "Clipboard command failed",
        ));
    }
    Ok(output.stdout)
}

pub fn copy(out: &mut impl Write, data: &[u8]) -> io::Result<&'static str> {
    // Clipboard helpers can fork and hold pipes open, so discard their output.
    let send = |program, args: &[&str]| run(program, args, data, Stdio::null()).is_ok();
    if env::var_os("WAYLAND_DISPLAY").is_some() && send("wl-copy", &[]) {
        return Ok("Copied");
    }
    if env::var_os("DISPLAY").is_some()
        && (send("xclip", &["-selection", "clipboard", "-in"])
            || send("xsel", &["--clipboard", "--input"]))
    {
        return Ok("Copied");
    }

    // OSC 52 also works over SSH in terminals that allow clipboard writes.
    let encoded = run("base64", &["-w0"], data, Stdio::piped())?;
    out.write_all(b"\x1b]52;c;")?;
    out.write_all(&encoded)?;
    out.write_all(b"\x07")?;
    Ok("Sent to terminal clipboard (OSC 52)")
}
