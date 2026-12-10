# local-vault: plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** App local de Windows 11 que guarda contraseñas y comandos de consola en un archivo KDBX 4 cifrado, sin red.

**Architecture:** Todo lo sensible vive en Rust: abrir, guardar, buscar, copiar y bloquear. La interfaz React recibe listas sin contraseñas; un secreto solo cruza a la interfaz cuando el usuario lo muestra o lo edita. Al bloquear, Rust descarta la base abierta y la interfaz desmonta todas sus vistas.

**Tech Stack:** Tauri 2, Rust (≥ 1.89, lo exige `keepass`), React + TypeScript + Vite, Vitest, crates `keepass` 0.18.7 (feature `save_kdbx4`) y `windows`.

**Spec:** `02-local-vault.md` (diseño) y `00-vision-general_1.md` (decisiones comunes).

## Global Constraints

- Solo Windows 11. Sin telemetría, cuentas, nube ni actualizaciones automáticas.
- Sin criptografía propia: cifrado y derivación, siempre a través de `keepass`.
- KDBX 4 con Argon2. Los comandos van en el grupo `Comandos`; los logins, en `Logins`.
- Ningún secreto en claro en disco: ni temporales, ni registros, ni almacenamiento del WebView.
- Ninguna conexión de red. No se añade ningún plugin de Tauri de HTTP, shell o updater.
- Portapapeles: las contraseñas se excluyen del historial y se borran a los 20 s (ajustable). Los comandos no se borran.
- Dependencias fijadas con `Cargo.lock` y `package-lock.json`; se revisa la licencia de cada dependencia directa.
- Textos de la interfaz en español.

## Decisiones que el diseño dejaba abiertas

| Tema | Propuesta |
|---|---|
| Bloqueo por inactividad | 5 min, ajustable de 1 a 60; también al bloquear la sesión de Windows |
| Contraseña maestra | Mínimo 12 caracteres, sin reglas de composición; aviso de que no se puede recuperar |
| Argon2 | Argon2id, 64 MiB, 10 iteraciones, paralelismo 4 |
| Comandos | Un clic **copia**; la app no los ejecuta |
| Borrado de entradas | Definitivo, con confirmación |
| Ajustes | `%LOCALAPPDATA%\local-vault\settings.json`: solo ruta de la bóveda, minutos y segundos. Sin ruta del archivo clave |
| Atajos | `Ctrl+F` buscar, `Ctrl+N` nueva, `Ctrl+L` bloquear, `Enter` copiar |

## Riesgos conocidos

1. **`keepass` califica de «experimental» su escritura de KDBX 4.1.** Tampoco consta en su README una auditoría, aunque el diseño la describe como librería «ya auditada». Mitigación: releer cada archivo antes de sustituir el anterior, conservar un `.bak` cifrado y probar la compatibilidad con `keepassxc-cli`. Si la Tarea 1 falla con KeePassXC, se para y se replantea la librería.
2. **El firewall por ejecutable no cubre WebView2.** La interfaz corre en `msedgewebview2.exe`, compartido con otras apps. Mitigación: cortar su red con argumentos de arranque y medirlo (Tarea 8). Si aun así conecta, la alternativa es incluir un WebView2 propio y bloquear esa ruta, a costa de tamaño y de actualizarlo a mano.
3. **La memoria no se puede blindar del todo.** Windows puede paginarla a disco y JavaScript no permite borrar cadenas. Se reduce el tiempo de exposición, no se elimina.

## Review Focus

1. La bóveda se modificó con KeePassXC mientras estaba abierta: guardar avisa y no la pisa (Tarea 3).
2. Corte o disco lleno al guardar: la bóveda anterior sigue abriéndose (Tarea 3).
3. El usuario copia otra cosa antes de los 20 s: no se borra lo suyo (Tarea 4).
4. El archivo contiene grupos o campos creados con KeePassXC: se conservan al guardar (Tarea 2).
5. Bloqueo con un formulario a medias: se descarta y no queda ningún secreto en pantalla (Tarea 7).

## Estructura de archivos

| Archivo | Responsabilidad |
|---|---|
| `src-tauri/src/vault.rs` | Crear, abrir y modificar la base KDBX |
| `src-tauri/src/storage.rs` | Guardado atómico, conflictos y exportación |
| `src-tauri/src/model.rs` | Tipos compartidos y `VaultError` |
| `src-tauri/src/clipboard.rs` | Portapapeles de Windows |
| `src-tauri/src/generator.rs` | Generador de contraseñas |
| `src-tauri/src/session.rs` | Estado abierto/bloqueado e inactividad |
| `src-tauri/src/settings.rs` | Ajustes no sensibles |
| `src-tauri/src/commands.rs` | Comandos Tauri, sin lógica propia |
| `src/api.ts` | Única puerta de la interfaz hacia Rust |
| `src/views/` | `Unlock`, `VaultList`, `LoginForm`, `CommandForm`, `Settings` |
| `scripts/` | `firewall.ps1`, `check-network.ps1` |

Pruebas de Rust: `cargo test --manifest-path src-tauri/Cargo.toml`. Pruebas de interfaz: `npx vitest run`. Cada tarea escribe primero las pruebas indicadas, comprueba que fallan, implementa, comprueba que pasan y hace commit en la rama `feat/local-vault`.

---

## Hito 0: preparación del PC

Faltan Rust y las herramientas de C++ de Visual Studio. Node 24 y WebView2 ya están.

- [ ] Instalar `Rustlang.Rustup`, `Microsoft.VisualStudio.2022.BuildTools` (carga de trabajo C++) y `KeePassXCTeam.KeePassXC` con winget, **con permiso del usuario**.
- [ ] `rustc -V` muestra 1.89 o superior y `keepassxc-cli --version` responde.

## Hito 1: motor cifrado

### Task 1: Esqueleto, crear y abrir

**Files:** Create: proyecto Tauri `react-ts`, `model.rs`, `vault.rs`, `src-tauri/tests/interop.rs`. Move: `02-local-vault.md` → `docs/design.md`, `00-vision-general_1.md` → `docs/vision-general.md`.

**Interfaces — Produces:**
- `struct Credentials { password: SecretString, key_file: Option<PathBuf> }`
- `Vault::create(creds: &Credentials) -> Result<Vault, VaultError>`
- `Vault::from_bytes(bytes: &[u8], creds: &Credentials) -> Result<Vault, VaultError>`
- `Vault::to_bytes(&self, creds: &Credentials) -> Result<Vec<u8>, VaultError>`
- `enum VaultError { BadCredentials, WeakPassword, Corrupt, Conflict, Locked, NotFound, Io(String) }`, sin secretos en sus mensajes

- [ ] Pruebas en `vault.rs`: `roundtrip_password`, `roundtrip_key_file`, `wrong_password_is_bad_credentials`, `missing_key_file_is_bad_credentials`, `truncated_file_is_corrupt`, `eleven_chars_is_weak_password`, `uses_kdbx4_argon2id`.
- [ ] Prueba `keepassxc_opens_our_file`: `keepassxc-cli ls` sobre una bóveda recién creada termina con código 0 y lista `Logins/` y `Comandos/`.
- [ ] Implementar. **Punto de control: si falla la compatibilidad, parar y consultar.**
- [ ] Commit `feat: create and open KDBX4 vaults`.

### Task 2: Entradas y búsqueda

**Files:** Modify: `model.rs`, `vault.rs`.

**Interfaces — Produces:**
- `LoginInput { site, url, username, password, notes }`
- `CommandInput { title, command, interpreter: Interpreter, tags: Vec<String>, description }`
- `enum Interpreter { PowerShell, Cmd, Bash }`
- `enum EntryInput { Login(LoginInput), Command(CommandInput) }`
- `EntrySummary { id: Uuid, kind, title, subtitle, tags }`, sin contraseña ni texto del comando
- `Vault::{add(EntryInput) -> Uuid, update(Uuid, EntryInput), delete(Uuid), get(Uuid) -> EntryInput, search(&str) -> Vec<EntrySummary>}`; todos devuelven `Result` salvo `search`

Los logins usan los campos estándar de KeePass. En los comandos, `Title` es el título, `Notes` la descripción, las etiquetas son las nativas, y `Command` (protegido) e `Interpreter` son campos personalizados.

- [ ] Pruebas: `login_roundtrip`, `command_roundtrip` (comando multilínea con comillas y `ñ`), `search_ignores_case_and_accents`, `search_matches_tags_and_command_text`, `search_never_matches_passwords`, `summary_json_has_no_secret`, `unknown_groups_and_fields_survive_save`.
- [ ] Prueba de compatibilidad: `keepassxc-cli show -s` devuelve la contraseña guardada.
- [ ] Implementar editando las entradas en su sitio, sin reconstruirlas. Commit `feat: login and command entries`.

### Task 3: Guardado seguro y exportación

**Files:** Create: `storage.rs`.

**Interfaces — Produces:**
- `VaultFile::{create(path, creds), open(path, creds)} -> Result<VaultFile, VaultError>`, con `vault: Vault` público; `create` no sobrescribe un archivo existente
- `VaultFile::save(&mut self) -> Result<(), VaultError>`
- `VaultFile::export_to(&self, dest: &Path) -> Result<(), VaultError>`

Orden de `save`: comparar el SHA-256 del disco con el de la última lectura; cifrar en memoria; releer esos bytes con `from_bytes`; escribir `<nombre>.tmp` en la misma carpeta y sincronizar; sustituir con `ReplaceFileW`, dejando el anterior en `<nombre>.bak`.

- [ ] Pruebas: `save_then_reopen`, `external_change_returns_conflict_and_keeps_file`, `failed_write_keeps_previous_vault`, `create_refuses_existing_file`, `export_opens_with_same_credentials`, `no_plaintext_marker_in_folder` (busca una contraseña conocida en todos los archivos generados).
- [ ] Implementar. Commit `feat: atomic save and encrypted export`.

## Hito 2: integración con Windows

### Task 4: Portapapeles

**Files:** Create: `clipboard.rs`.

**Interfaces — Produces:**
- `copy_secret(text: &str) -> Result<u32, VaultError>`: devuelve el número de secuencia del portapapeles
- `copy_command(text: &str) -> Result<(), VaultError>`
- `clear_if_unchanged(sequence: u32) -> Result<bool, VaultError>`

`copy_secret` añade `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory = 0` y `CanUploadToCloudClipboard = 0`. `copy_command` añade solo el último: sigue en el historial local, pero no sale del PC.

- [ ] Pruebas, ejecutadas en serie: `secret_sets_exclusion_formats`, `command_blocks_cloud_only`, `clears_own_secret`, `does_not_clear_newer_content`.
- [ ] Implementar. Commit `feat: private clipboard`.

### Task 5: Generador, ajustes y sesión

**Files:** Create: `generator.rs`, `settings.rs`, `session.rs`, `commands.rs`. Modify: `lib.rs`.

**Interfaces — Produces:**
- `generate(opts: GeneratorOptions { length: u8, upper, lower, digits, symbols: bool }) -> Result<String, VaultError>`: longitud de 8 a 128, 20 por defecto, con `OsRng` y selección uniforme
- `Settings { vault_path: Option<PathBuf>, lock_minutes: u8, clipboard_seconds: u16 }`: por defecto 5 y 20; rangos 1–60 y 5–120
- `Session::{unlock, lock, touch, is_expired(now: Instant) -> bool}`
- Comandos Tauri: `create_vault`, `unlock`, `lock`, `status`, `touch`, `search`, `get_entry`, `add_entry`, `update_entry`, `delete_entry`, `copy_password(id)`, `copy_username(id)`, `copy_command(id)`, `generate_password`, `export_vault`, `get_settings`, `set_settings`. Evento `vault-locked`

- [ ] Pruebas: `has_every_selected_class`, `no_classes_is_error`, `expires_after_configured_minutes`, `touch_resets_timer`, `locked_session_rejects_every_entry_command`, `lock_clears_pending_secret`, `corrupt_settings_fall_back_to_defaults`, `settings_json_has_only_three_keys`.
- [ ] Implementar. Rust controla el temporizador y bloquea también con `WTS_SESSION_LOCK`. Al cerrar la app se borra del portapapeles el secreto pendiente. Una sola instancia, mediante mutex con nombre.
- [ ] Commit `feat: session, auto-lock and password generator`.

## Hito 3: interfaz

Usar la skill `frontend-design:frontend-design` antes de escribir las vistas.

### Task 6: Desbloqueo, lista y copia

**Files:** Create: `src/api.ts`, `src/App.tsx`, `src/views/Unlock.tsx`, `src/views/VaultList.tsx` y sus `.test.tsx`.

**Interfaces — Consumes:** comandos de la Tarea 5. **Produces:** `api.ts`, con una función tipada por comando.

- [ ] Pruebas: crear exige repetir la contraseña; una contraseña errónea muestra «Contraseña o archivo clave incorrectos» y vacía el campo; la lista filtra por Todo, Logins y Comandos; un clic en Copiar llama a `copyCommand(id)` o `copyPassword(id)`; tras copiar una contraseña aparece la cuenta atrás.
- [ ] Implementar. Commit `feat: unlock and search UI`.

### Task 7: Formularios, ajustes y bloqueo

**Files:** Create: `src/views/LoginForm.tsx`, `CommandForm.tsx`, `Settings.tsx` y sus `.test.tsx`.

- [ ] Pruebas: la contraseña empieza oculta; Generar rellena el campo; borrar pide confirmación; un `Conflict` muestra «La bóveda ha cambiado en el disco», con opción de exportar una copia y recargar; `vault-locked` con un formulario a medias deja solo la pantalla de desbloqueo.
- [ ] Implementar, con los atajos de la tabla. La actividad de teclado y ratón llama a `touch` como máximo una vez cada 10 s. Commit `feat: entry forms and settings`.

## Hito 4: privacidad y entrega

### Task 8: Sin red y sin rastro

**Files:** Create: `scripts/firewall.ps1`, `scripts/check-network.ps1`. Modify: `tauri.conf.json`, `capabilities/default.json`, `lib.rs`.

- [ ] CSP `default-src 'self'`, con `connect-src` limitado al IPC de Tauri; solo los permisos que use la interfaz; navegación externa denegada; herramientas de desarrollo desactivadas en release.
- [ ] WebView en modo incógnito, sin autorrelleno ni guardado de contraseñas, y con red cortada por argumentos: `--disable-background-networking --disable-component-update --host-resolver-rules="MAP * ~NOTFOUND , EXCLUDE tauri.localhost"`.
- [ ] `firewall.ps1 -ExePath <ruta> [-Remove]`: exige administrador, es repetible y crea con `netsh advfirewall` la regla de salida `local-vault (bloquear salida)`.
- [ ] `check-network.ps1 -ExePath <ruta> [-Seconds 120]`: vigila las conexiones TCP y el DNS del proceso **y de todos sus descendientes**, incluido WebView2. Código 1 si aparece alguna que no sea de loopback.
- [ ] Verificar que el script falla con un proceso que sí conecta y que pasa con la app de release **sin** la regla de firewall, mientras se usa.
- [ ] Buscar una contraseña de prueba en `%LOCALAPPDATA%` de la app tras usarla: cero resultados. Commit `feat: network lockdown and checks`.

### Task 9: Instalador y documentación

**Files:** Create: `README.md`, `docs/licencias.md`.

- [ ] Instalador NSIS con `npx tauri build`, sin descargar WebView2 durante la instalación.
- [ ] README: instalación, firewall, copias, apertura con KeePassXC y límites de seguridad. `docs/licencias.md`: licencia de cada dependencia directa.
- [ ] Recorrido manual en la app instalada: crear, añadir ambos tipos, buscar, copiar, esperar el borrado, bloquear, reabrir, exportar y abrir la copia en KeePassXC.
- [ ] Commit `docs: install and security notes`.

## Fuera de este plan

`local-toolbox` y `live-captions-firefox`, que tienen sus propios repositorios. También autorrelleno, sincronización, móvil y compartir. La licencia sigue siendo la Apache-2.0 que ya tiene el repo; la visión general propone GPL-3.0 y deja la decisión para cuando se publique.
