<div align="center">

<img src="assets/icon.svg" width="112" alt="The Vault logo: a safe combination dial">

# The Vault

**Passwords, backup codes, API keys, console commands and secure notes, encrypted on your PC.**

A small native Windows app. No browser engine, no cloud, no accounts, no master password.

![Windows 11](https://img.shields.io/badge/Windows-11-1D6A55)
![Rust](https://img.shields.io/badge/Rust-native-A97F1E)
![KeePass KDBX 4](https://img.shields.io/badge/KeePass-KDBX%204-3F6587)
![~8 MB RAM](https://img.shields.io/badge/RAM-~8%20MB-2B6E62)
![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-1F2A27)

### [⬇️ Download TheVault.exe](https://github.com/YssfDevOps/TheVault/releases/latest/download/TheVault.exe)

<sub>Windows 11 · 64-bit · single portable file · [all releases](https://github.com/YssfDevOps/TheVault/releases)</sub>

<img src="docs/screenshots/password.png" width="820" alt="The Vault showing a saved login">

</div>

---

## ✨ What it keeps

| | Type | What you get |
| --- | --- | --- |
| 🔑 | **Passwords** | Site, username, password and notes. A strength badge, a warning when you reuse a password, and a button that opens the site. |
| 🛡️ | **Backup codes** | Paste the codes exactly as the site shows them (one per line, in columns or separated by commas). **Copy next** copies the first unused code and crosses it off. You can also tick codes by hand, and the list shows how many you have left. |
| `{}` | **API keys** | Secret key, optional key ID, a link to the provider's dashboard and an expiry date. Keys that expire soon are flagged in the list. |
| ⌨️ | **Commands** | PowerShell, CMD or Bash snippets with tags and a description, ready to copy. |
| 📝 | **Secure notes** | Wi-Fi keys, PINs, licence keys, anything else. Hidden until you reveal it. |

Mark anything as a ⭐ **favourite** to find it under *Favoritos*. Search covers names, users, sites and tags, and never searches secrets.

> The interface is in Spanish.

## 🎲 Password generator

Three modes:

- **Random:** 8–64 characters, with each character set switchable and an option to skip look-alikes (`I l 1 O 0 o`).
- **Memorable:** 3–10 pronounceable words such as `Tirula-Bakemo-Sorine7-Lupavi`. You choose the separator, capitals and a number.
- **PIN:** 4–12 digits.

The generator shows the strength in bits and how long a brute-force attack would take. Digits and symbols are coloured so the password is easy to read out. It remembers your last settings.

<table>
<tr>
<td><img src="docs/screenshots/backup-codes.png" alt="Backup codes with used ones crossed off"></td>
<td><img src="docs/screenshots/generator.png" alt="The password generator"></td>
</tr>
<tr>
<td align="center">Backup codes: copy the next one, cross it off</td>
<td align="center">Password generator</td>
</tr>
<tr>
<td><img src="docs/screenshots/api-key-dark.png" alt="An API key with its expiry date, in dark mode"></td>
<td><img src="docs/screenshots/command-dark.png" alt="A saved PowerShell command, in dark mode"></td>
</tr>
<tr>
<td align="center">API keys with expiry dates (dark mode)</td>
<td align="center">Commands, ready to copy</td>
</tr>
</table>

## 🔐 Security, kept simple

- **Standard encrypted file:** the vault is a KeePass file (`.kdbx`, AES-256 + Argon2id). It also opens in [KeePassXC](https://keepassxc.org).
- **Opens by itself:** the vault's key is protected by your Windows account (DPAPI), so there's nothing to type.
- **Clipboard cleanup:** copied secrets are deleted after 1 minute (30 seconds, 2 or 5 minutes in **Ajustes**) and never appear in the `Win+V` history. A countdown in the sidebar shows when, and its ✕ clears the clipboard right away. Closing the app clears it too.
- **Hidden by default:** passwords, keys, codes and notes stay hidden until you reveal them.

## 🪶 Light by design

The Vault draws its own interface with a native renderer instead of embedding a web browser.

| Measured on Windows 11 | The Vault 2.0 |
| --- | --- |
| Processes | **1** |
| Private memory with a 75-entry vault open | **~8 MB** |
| CPU while idle | **~0%** (no background threads or polling) |
| Start-up to window | **~50 ms** (~200 ms on a cold start) |
| After closing | **nothing left running** |
| Download | a single `.exe`, ~14 MB, nothing to install |

It follows Windows' light or dark mode, title bar included, or you can pick one in **Ajustes**.

## 🚀 Getting started

1. **[Download `TheVault.exe`](https://github.com/YssfDevOps/TheVault/releases/latest/download/TheVault.exe)** from the latest release. There's nothing to install.
2. Put it anywhere you like (for example in `C:\Programs\TheVault`). The first time it opens, it adds itself to the Start menu, so you can find it by typing *The Vault* in Windows search. You can turn this off in **Ajustes**.
3. On first launch, click **Crear bóveda** and choose where to save your vault.
4. That's it. From now on The Vault opens your vault automatically.

> [!WARNING]
> **Windows will warn you the first time you run it.** `TheVault.exe` isn't code-signed (a signing certificate costs money), so Windows treats it as coming from an unknown publisher.
>
> - **"Windows protected your PC" (SmartScreen):** click **More info → Run anyway**. Windows remembers it afterwards.
> - **Blocked by Smart App Control:** if it's turned on, Windows may block the file outright with no way to run it. You can build it yourself (see *Building from source* below) or turn Smart App Control off in *Windows Security → App & browser control*. Check what turning it off means on your version of Windows before doing it.
> - **Want to check the file?** Every release is built by GitHub Actions straight from this repository's code (see [the workflow](.github/workflows/release.yml)). Next to the `.exe` there's a `TheVault.exe.sha256` file. Compare it with `Get-FileHash .\TheVault.exe` in PowerShell.

<img src="docs/screenshots/first-run.png" width="680" alt="An empty vault offering the five kinds of entry">

## ⌨️ Shortcuts

| Keys | Action |
| --- | --- |
| `Ctrl+N` | New entry (then `1`–`5` to pick the type) |
| `Ctrl+F` | Search |
| `↑` `↓` | Move through the list |
| `Ctrl+G` | Password generator |
| `Ctrl+,` | Settings |
| `Enter` | Save the form (from any single-line field) |
| `Esc` | Close a dialog, cancel a form or clear the search |
| Double-click an entry | Copy its password, next code, key, command or note |

## 💾 Backups & moving to a new PC

Your vault's key is tied to your Windows account. **If you reinstall Windows or switch PCs, you'll need an exported copy**, so make one now and then.

**Ajustes → Exportar una copia** saves two files side by side:

| File | What it is |
| --- | --- |
| `name.kdbx` | the vault itself |
| `name.keyx` | its key file |

Keep them somewhere safe, such as a USB drive. Anyone holding both files can open the vault.

To restore, click **Abrir una bóveda**, pick the `.kdbx`, then its `.keyx`.

In KeePassXC, leave the password empty and choose the `.keyx` as the key file. Each type of entry is a group there (`Logins`, `Códigos de respaldo`, `Claves API`, `Comandos`, `Notas`), and an API key's expiry is the KeePass expiry date.

Your settings and the protected key live in `%LOCALAPPDATA%\TheVault`.

## 📦 Publishing a new version

Bump `version` in `Cargo.toml`, commit, then push a tag:

```powershell
git tag v2.0.0
```

```powershell
git push origin v2.0.0
```

GitHub Actions builds `TheVault.exe` on Windows, runs the tests and publishes it as a new release with its SHA-256 checksum.

## 🛠️ Building from source

You'll need [Rust](https://rustup.rs) 1.95+ with the MSVC toolchain and Visual Studio Build Tools (C++).

```powershell
cargo build --release
```

The app is `target\release\TheVault.exe`.

| Command | What it does |
| --- | --- |
| `cargo test` | Runs the tests. The interoperability tests need KeePassXC 2.8 installed. |
| `cargo run --example shots -- shots` | Renders every screen to PNG without opening a window. Add `oscuro` for dark mode. |
| `$env:SLINT_EMIT_DEBUG_INFO=1; cargo run --example e2e -- e2e` | Drives the real app without a window (hover, copy, codes, long passwords and keys, the smallest window) on a throwaway vault, saves screenshots and fails if anything breaks. |
| `cargo run --example icon` | Rebuilds `assets/icon.ico` and the PNG icons from `assets/icon.svg`. |

## 🧱 Built with

[Rust](https://www.rust-lang.org) · [Slint](https://slint.dev) · [`keepass`](https://crates.io/crates/keepass) · [`rfd`](https://crates.io/crates/rfd)

Made with Slint, used under the Slint Royalty-free License 2.0. Dependency licenses are listed in
[docs/licencias.md](docs/licencias.md).

## 📄 License

[Apache License 2.0](LICENSE)
