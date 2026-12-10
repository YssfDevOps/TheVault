<div align="center">

<img src="src-tauri/icons/icon.svg" width="96" alt="local-vault icon">

# local-vault

**A simple, encrypted home for your website logins and console commands on Windows.**

No accounts, no cloud, no master password: open the app and your vault is there.

![Windows 11](https://img.shields.io/badge/Windows-11-16302B)
![Tauri 2](https://img.shields.io/badge/Tauri-2-C9A13B)
![KeePass KDBX 4](https://img.shields.io/badge/KeePass-KDBX%204-5E7A6E)
![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-1B2421)

</div>

---

## ✨ Features

- 🔐 **Encrypted storage**: everything lives in a standard KeePass file (`.kdbx`, AES-256 + Argon2id).
- 🚪 **Opens by itself**: the vault key is protected by your Windows account, so there's nothing to type.
- 🌐 **Website logins**: site, URL, username, password and notes.
- ⌨️ **Console commands**: PowerShell, CMD or Bash snippets with tags and a description, one click to copy.
- 🔎 **Instant search** across everything except passwords, with accent-insensitive matching.
- 🎲 **Password generator**: choose the length (8–128), the character types and whether to skip look-alikes (`I l 1 O 0 o`).
- 📋 **Clipboard cleanup**: copied passwords disappear after 20 seconds and stay out of `Win+V` history.
- 💾 **Backups**: export a copy whenever you like. It also opens in [KeePassXC](https://keepassxc.org).

> The interface is in Spanish.

## 🚀 Getting started

1. Run the installer `local-vault_0.1.0_x64-setup.exe` (per-user, no admin rights needed).
2. On first launch, click **Crear bóveda** and choose where to save your vault.
3. That's it. From now on the app opens your vault automatically.

## 🧭 Everyday use

| To… | Do this |
| --- | --- |
| Search | Type in the box at the top left, or press `Ctrl+F` |
| Add a login | **Nuevo login** or `Ctrl+N` |
| Add a command | **Nuevo comando** or `Ctrl+Shift+N` |
| Copy a password or command | Use the copy button in the list or in the detail view |
| Generate a password | **Generador** |
| Make a backup | **Ajustes → Exportar una copia** |

## 💾 Backups & moving to a new PC

Your vault's key is tied to your Windows account. **If you reinstall Windows or switch PCs, you'll need an exported copy**, so make one now and then.

**Exportar una copia** saves two files side by side:

| File | What it is |
| --- | --- |
| `name.kdbx` | the vault itself |
| `name.keyx` | its key file |

Keep them somewhere safe, such as a USB drive. Anyone holding both files can open the vault.

To restore, click **Abrir una bóveda**, pick the `.kdbx`, then its `.keyx`.
In KeePassXC, leave the password empty and choose the `.keyx` as the key file.

## 🛠️ Building from source

You'll need [Rust](https://rustup.rs) (MSVC toolchain), Visual Studio Build Tools (C++) and Node.js 20+.

```powershell
npm ci
```

```powershell
npx tauri build
```

The installer ends up in `src-tauri\target\release\bundle\nsis\`.

To run the tests:

```powershell
npm test
```

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

The interoperability tests need KeePassXC 2.8 installed.

## 🧱 Built with

[Tauri 2](https://tauri.app) · [Rust](https://www.rust-lang.org) · [React](https://react.dev) · [`keepass`](https://crates.io/crates/keepass) crate

Dependency licenses are listed in [docs/licencias.md](docs/licencias.md).

## 📄 License

[Apache License 2.0](LICENSE)
