# tt

**tt** is a tiny, keyboard-driven file explorer for Linux terminals.
Keeping it tiny is a core design goal. The current x86_64 release build
is about **650 KiB** and uses no third-party Rust crates.

Browse a project, narrow a directory down to a few matching files, or find
the largest download and copy its path. Edit the full path to rename or move
a file. Deletion is permanent and requires confirmation. Only empty directories
can be deleted.

![tt browsing a directory with file sizes, modification dates, and permissions](docs/screenshots/browse.png)

<details>
<summary>Live filtering with PDFs sorted by size</summary>

![Six matching PDF files in tt, largest first](docs/screenshots/filter.png)

</details>

On narrow terminals, tt hides columns to leave room for filenames. It skips
recursive directory size calculations so you can browse without waiting for a
scan of the entire tree.

## Quick install

On x86_64 Linux, run

```sh
curl -fsSL https://raw.githubusercontent.com/mikemasam/tt/master/install.sh | bash
```

The [installer](install.sh) downloads the latest release, verifies its SHA-256
checksum, and installs it at `~/.local/bin/tt` without `sudo`. If your shell
can't find `tt`, follow [Adding tt to PATH](#adding-tt-to-path).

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

Run `tt --update` to install a newer stable GitHub release. Use
`tt --upgrade` to reinstall even when already up to date.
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

Help keep tt tiny by keeping changes focused and using the Rust standard
library where possible. Before opening a pull request, run these checks locally.

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

*tt was built with the help of AI coding tools.*
