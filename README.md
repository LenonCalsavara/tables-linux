# Tables for Linux

An unofficial Linux port of [Tables by Taylor Otwell](https://github.com/taylorotwell/tables), a small spreadsheet built with Rust and [Rune](https://github.com/anomalyco/rune). This branch keeps the upstream spreadsheet engine and file format. It adds Linux desktop packaging, CSV shortcuts, folder discovery and Codex integration.

> **Licensing and removal notice**
>
> This independent project has no affiliation with or endorsement from Taylor Otwell or Laravel. The upstream repository at [f5bf991](https://github.com/taylorotwell/tables/tree/f5bf991) did not specify a license. All rights to the original code and assets remain with their respective owners. This notice grants no rights to redistribute them.
>
> If Taylor Otwell or another rights holder requests removal, we will take down this fork and its distributed builds promptly. If upstream adds or changes its license, we will suspend distribution, review the terms and remove any material we cannot distribute under those terms. Please contact the fork maintainer through GitHub for removal requests.

## Run locally

Use a Linux desktop with Vulkan support, Wayland or X11, Rust 1.99.1 and a C linker. A desktop portal provides file dialogs. The app supports formulas, formatting, CSV import and export, undo and recently deleted tables.

```sh
cargo test --locked
cargo run --release --locked
```

Use Ctrl+O to import CSV, Ctrl+Shift+E to export and Ctrl+Z to undo. Select a folder in the sidebar for file sync. Tables detects common folders such as Dropbox and Nextcloud. Use a separate sync client to transfer files between machines. Local settings follow XDG_CONFIG_HOME and default to ~/.config/app.tables.

## Build local packages

On Ubuntu, install build-essential, curl, git, ca-certificates, desktop-file-utils, dpkg-dev, xz-utils and squashfs-tools alongside Rust. Run on the target architecture (x86_64 or aarch64). The packaging script downloads a SHA-256 pinned AppImage runtime. Set APPIMAGE_RUNTIME to a matching local runtime for offline packaging. If the upstream continuous release changes, verify the new runtime before updating its digest.

```sh
scripts/linux.sh
(cd dist && sha256sum -c "SHA256SUMS-$(uname -m)")
```

Run the AppImage directly or install the Debian package. Both use the build host's glibc ABI. The local Ubuntu 25.10 x86_64 build needs glibc 2.39 or newer. For older systems build locally. No automatic updater runs on Linux.

```sh
./dist/Tables-0.1.3-x86_64.AppImage
# Without FUSE
APPIMAGE_EXTRACT_AND_RUN=1 ./dist/Tables-0.1.3-x86_64.AppImage
# Debian package
sudo apt install ./dist/tables-linux_0.1.3-1_amd64.deb
```

## Connect an agent

Connected clients can read and modify tables. The sidebar offers Codex when its config.toml exists in CODEX_HOME or ~/.codex. Alternatively, after installing the Debian package, run one of these commands. For AppImage use its permanent absolute path in place of the executable /usr/bin/tables.

```sh
codex mcp add tables -- /usr/bin/tables mcp
claude mcp add --scope user tables -- /usr/bin/tables mcp
```

For macOS see [upstream](https://github.com/taylorotwell/tables).
