# Tables for Linux

An unofficial Linux port of [Tables by Taylor Otwell](https://github.com/taylorotwell/tables), a small spreadsheet built with Rust and [Rune](https://github.com/anomalyco/rune). This branch keeps the upstream spreadsheet engine and file format. It adds Linux desktop packaging, CSV shortcuts, folder discovery and Codex integration.

> **Licensing and removal notice**
>
> This independent project has no affiliation with or endorsement from Taylor Otwell or Laravel. The upstream repository at [f5bf991](https://github.com/taylorotwell/tables/tree/f5bf991) did not specify a license. All rights to the original code and assets remain with their respective owners. This notice grants no rights to redistribute them.
>
> If Taylor Otwell or another rights holder requests removal, we will take down this fork and its distributed builds promptly. If upstream adds or changes its license, we will suspend distribution, review the terms and remove any material we cannot distribute under those terms. Please contact the fork maintainer through GitHub for removal requests.

## Run locally

Use a Linux desktop with Vulkan support, Wayland or X11, Rust 1.99.1 and a C linker. A desktop portal provides file dialogs. The app supports formulas, formatting, Excel and CSV import and export, undo and recently deleted tables.

```sh
cargo test --locked
cargo run --release --locked
```

Use Ctrl+O to import XLSX, CSV, TSV or TXT, Ctrl+Shift+E to export CSV and Ctrl+Z to undo. Select a folder in the sidebar for file sync. Tables detects common folders such as Dropbox and Nextcloud. Use a separate sync client to transfer files between machines. Local settings follow XDG_CONFIG_HOME and default to ~/.config/app.tables.

## Excel workbooks

Open an `.xlsx` file with Ctrl+O, drop it onto the window, or run `tables "/path/to/workbook.xlsx"`. The Debian package also registers Tables in the file manager’s **Open With** menu. Opening a file again imports another copy.

Each worksheet, including hidden worksheets, becomes an independent table. Editing the table leaves the original file unchanged. Use **⋯ → Export Excel…** to save the current table as a new workbook. Use MCP to combine several tables into one file.

Supported formulas recalculate in Tables. For unsupported formulas, including references between sheets, Tables imports the cached result when present. That result may be outdated. Without a cached result the formula is kept as plain text. A warning reports both counts. Keep the original for charts, merged cells, conditional formatting and other Excel-specific features. The import supports basic formatting and rejects workbooks with populated cells beyond 100,000 rows or 702 columns. Legacy .xls and macro-enabled .xlsm files are unsupported.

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

Only connect trusted clients. They can read and modify tables, import accessible local XLSX files, and write new XLSX files wherever the application has permission.

- `import_xlsx` accepts `{"path":"/absolute/input.xlsx"}` and returns `tables` (IDs in worksheet order) and an optional warning.
- `export_xlsx` accepts `{"path":"/absolute/output.xlsx","tables":["first-id","second-id"]}`. The destination must be new. Use the IDs from import or `list_tables`.

Restart the client after upgrading Tables to refresh the tool list.

The sidebar offers Codex when its config.toml exists in CODEX_HOME or ~/.codex. Alternatively, after installing the Debian package, run one of these commands. For AppImage use its permanent absolute path in place of the executable /usr/bin/tables.

```sh
codex mcp add tables -- /usr/bin/tables mcp
claude mcp add --scope user tables -- /usr/bin/tables mcp
```

For macOS see [upstream](https://github.com/taylorotwell/tables).
