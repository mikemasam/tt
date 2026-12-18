# Updating tt

Run these commands to check for a newer stable release and verify the installed version.

```sh
tt --update
tt --version
```

Use `tt --upgrade` to download and install the latest stable release
even if you already have that version. Neither command downgrades tt.

The updater needs write access to the installation directory. It verifies the
checksum and version of the download before replacing the installed copy.

If your version predates `--update`, follow the [manual installation instructions](README.md#download).

## Publishing a release

### 1. Prepare the version

Set the version in [Cargo.toml](Cargo.toml) and add a dated entry to
[CHANGELOG.md](CHANGELOG.md). For example, version `0.1.1` uses the Git tag
`v0.1.1`. Increase the version for each release. `tt --update` skips versions
that are equal to or older than the installed version.

### 2. Build on x86_64 Linux

From the project root, run

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release --locked
./target/release/tt --version
cp target/release/tt target/release/tt-linux-x86_64
```

Check that the printed version matches the release. Commit and push the
tested changes, including any updates to `Cargo.lock`.

### 3. Publish on GitHub

1. [Create a release](https://github.com/mikemasam/tt/releases/new) and tag the tested commit.
2. Copy the release notes from the changelog.
3. Upload **`target/release/tt-linux-x86_64`** as an uncompressed binary.
   The updater looks for that exact filename.
4. Publish it as the latest stable release.

### 4. Verify the update

From an older installation, run `tt --update` followed by `tt --version`.
For the first release, download the binary manually and check that
`tt --update` reports it is up to date.
