<div align="center">

<img src="assets/icon.svg" width="112" alt="The Vault logo: a vault door with a brass handwheel">

# The Vault

**Your website passwords and console commands, encrypted and one click away.**

A tiny native Windows app. No browser engine, no cloud, no accounts, no master password.

![Windows 11](https://img.shields.io/badge/Windows-11-13302A)
![Rust](https://img.shields.io/badge/Rust-native-C9A13B)
![KeePass KDBX 4](https://img.shields.io/badge/KeePass-KDBX%204-4F7466)
![~7 MB RAM](https://img.shields.io/badge/RAM-~7%20MB-2E7472)
![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-18221F)

### [⬇️ Download TheVault.exe](https://github.com/YssfDevOps/TheVault/releases/latest/download/TheVault.exe)

<sub>Windows 11 · 64-bit · single portable file · [all releases](https://github.com/YssfDevOps/TheVault/releases)</sub>

<img src="docs/screenshots/login.png" width="780" alt="The Vault showing a saved login">

</div>

---

## ✨ Features

- 🔐 **Encrypted vault**: everything lives in a standard KeePass file (`.kdbx`, AES-256 + Argon2id).
- 🚪 **Opens by itself**: the vault key is protected by your Windows account, so there's nothing to type.
- 🌐 **Logins**: site, URL, username, password and notes. Copy the password with one click.
- ⌨️ **Commands**: PowerShell, CMD or Bash snippets with tags and a description.
- 🔎 **Instant search** across everything except passwords, with tabs for logins and commands.
- 🎲 **Password generator**: pick the length, the character types and whether to skip look-alikes (`I l 1 O 0 o`).
- 📋 **Clipboard cleanup**: copied passwords disappear after 20 seconds and stay out of `Win+V` history.
- 💾 **Backups**: export a copy whenever you like. It also opens in [KeePassXC](https://keepassxc.org).

> The interface is in Spanish.

## 🪶 Light by design

The Vault draws its own interface with a native renderer instead of embedding a web browser.

| | The Vault | Typical web-view app |
| --- | --- | --- |
| Processes | **1** | 6–7 |
| Private memory with a vault open | **~7 MB** | ~165 MB |
| CPU while idle | **~0%** (no background timers) | small but constant |
| Start-up | **~60 ms** to window | — |

The comparison was measured on the same machine against this project's previous WebView2-based version.

## 🖼️ A closer look

<table>
<tr>
<td><img src="docs/screenshots/command.png" alt="A saved PowerShell command"></td>
<td><img src="docs/screenshots/generator.png" alt="The password generator"></td>
</tr>
<tr>
<td align="center">Commands, ready to copy</td>
<td align="center">Password generator</td>
</tr>
</table>

## 🚀 Getting started

1. **[Download `TheVault.exe`](https://github.com/YssfDevOps/TheVault/releases/latest/download/TheVault.exe)** from the latest release. There's nothing to install.
2. Put it anywhere you like (for example in `C:\Programs\TheVault`) and pin it to Start or the taskbar.
3. On first launch, click **Crear bóveda** and choose where to save your vault.
4. That's it. From now on The Vault opens your vault automatically.

> [!WARNING]
> **Windows will warn you the first time you run it.** `TheVault.exe` isn't code-signed (a signing certificate costs money), so Windows treats it as coming from an unknown publisher.
>
> - **"Windows protected your PC" (SmartScreen):** click **More info → Run anyway**. Windows remembers it afterwards.
> - **Blocked by Smart App Control:** if it's turned on, Windows may block the file outright with no way to run it. You can build it yourself (see *Building from source* below) or turn Smart App Control off in *Windows Security → App & browser control*. Check what turning it off means on your version of Windows before doing it.
> - **Want to check the file?** Every release is built by GitHub Actions straight from this repository's code (see [the workflow](.github/workflows/release.yml)). Next to the `.exe` there's a `TheVault.exe.sha256` file. Compare it with `Get-FileHash .\TheVault.exe` in PowerShell.

<img src="docs/screenshots/welcome.png" width="520" alt="The Vault welcome screen">

## ⌨️ Shortcuts

| Keys | Action |
| --- | --- |
| `Ctrl+F` | Search |
| `Ctrl+N` | New login |
| `Ctrl+Shift+N` | New command |
| `Enter` | Save the form |
| `Esc` | Close a dialog, cancel a form or clear the search |
| Double-click an entry | Copy its password or command |

## 💾 Backups & moving to a new PC

Your vault's key is tied to your Windows account. **If you reinstall Windows or switch PCs, you'll need an exported copy**, so make one now and then.

**Ajustes → Exportar una copia** saves two files side by side:

| File | What it is |
| --- | --- |
| `name.kdbx` | the vault itself |
| `name.keyx` | its key file |

Keep them somewhere safe, such as a USB drive. Anyone holding both files can open the vault.

To restore, click **Abrir una bóveda**, pick the `.kdbx`, then its `.keyx`.
In KeePassXC, leave the password empty and choose the `.keyx` as the key file.

Your settings and the protected key live in `%LOCALAPPDATA%\TheVault`.

## 📦 Publishing a new version

Bump `version` in `Cargo.toml`, commit, then push a tag:

```powershell
git tag v1.1.0
```

```powershell
git push origin v1.1.0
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
| `cargo run --example shots -- shots` | Renders every screen to PNG without opening a window. |

## 🧱 Built with

[Rust](https://www.rust-lang.org) · [Slint](https://slint.dev) · [`keepass`](https://crates.io/crates/keepass) · [`rfd`](https://crates.io/crates/rfd)

Made with Slint, used under the Slint Royalty-free License 2.0. Dependency licenses are listed in
[docs/licencias.md](docs/licencias.md).

## 📄 License

[Apache License 2.0](LICENSE)
