# tt

**tt** is a small, keyboard-driven file explorer for Linux terminals.
It’s written in Rust and uses no third-party crates.

Browse a project, narrow a directory down to a few matching files, or find
the largest download and copy its path. Browsing is read-only. When you open
a file, tt hands it to your desktop’s default application.

```text
 tt   ~/projects/tt/src
  Name ↑                                   Size  Modified UTC       Permissions
  ..
› clipboard.rs                          1.5 KiB  2026-12-18 11:22   rw-rw-r--
  help.txt                                986 B  2026-12-18 11:39   rw-rw-r--
  main.rs                              12.4 KiB  2026-12-18 11:39   rw-rw-r--
  screen.rs                             1.6 KiB  2026-12-18 11:33   rw-rw-r--
  terminal.rs                           2.9 KiB  2026-12-18 11:24   rw-rw-r--
  view.rs                               9.3 KiB  2026-12-18 11:36   rw-rw-r--
```

On narrow terminals, tt hides columns to leave room for filenames. It skips
recursive directory size calculations so you can browse without waiting for a
scan of the entire tree.

## Download

Open the [latest release](https://github.com/mikemasam/tt/releases/latest).
Under **Assets**, download the Linux binary for your CPU architecture
(`uname -m`). No Rust toolchain is required.

Save the binary as `tt`, then run these commands from the download directory
to install it for your user.

```sh
mkdir -p ~/.local/bin
cp tt ~/.local/bin/tt
chmod +x ~/.local/bin/tt
```

Or use this one-line shortcut instead of the three commands above.

```sh
install -Dm755 tt "$HOME/.local/bin/tt"
```

Verify the installation by running

```sh
~/.local/bin/tt --help
```

### Adding tt to PATH 

**Bash** (`/bin/bash`)

```sh
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.bashrc
source ~/.bashrc
```

**Zsh** (`/bin/zsh`)

```sh
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
source ~/.zshrc
```

Run `tt --help` to verify that the shortcut works.

## Install from source

You’ll need Rust 1.70 or newer, Cargo, and a Linux terminal with ANSI support
and `stty`. From the project root, run

```sh
cargo install --path . --locked --offline
tt --help
```

Cargo installs the binary in `~/.cargo/bin` by default. Make sure that
directory is on your `PATH`. For the full keyboard reference, see
[`tt --help`](src/help.txt).

To try tt without installing it, run `cargo run --release --offline`.

## Update

Run `tt --update` to install the latest stable GitHub release. This requires
`curl`, `jq`, `sha256sum`, and write access to the installation directory.
The updater checks GitHub’s SHA-256 digest before replacing the running binary.

## Optional integrations

| Feature | Linux tools |
| --- | --- |
| Open files in the default application | `xdg-open` from `xdg-utils` |
| Copy to the Wayland clipboard | `wl-copy` from `wl-clipboard` |
| Copy to the X11 clipboard | `xclip` or `xsel` |

Over SSH or without a desktop clipboard helper, tt can use `base64` and
OSC 52 to copy text. Your terminal must allow OSC 52 clipboard writes.

## Contributing

Bug reports and pull requests are welcome. If you find a bug, please include
steps to reproduce it and describe what you expected to happen.

Keep changes focused and dependencies minimal. Before opening a pull request,
run these checks locally.

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

*tt was built with the help of AI coding tools.*
