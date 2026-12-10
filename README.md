# local-vault

Una bóveda personal para Windows 11 que guarda **logins web** y **comandos de consola** cifrados en un
archivo KeePass (KDBX 4). Funciona sin conexión y sin cuentas. No pide nada para abrirse: la clave la protege tu cuenta de
Windows.

## Instalar

1. Ejecuta `local-vault_0.1.0_x64-setup.exe` (se instala solo para tu usuario, sin permisos de administrador).
2. La primera vez, pulsa **Crear bóveda** y elige dónde guardar el archivo `.kdbx`.
3. A partir de ahí, la app abre la bóveda sola cada vez que la inicias.

Necesita el WebView2 de Windows, que Windows 11 ya trae.

## Uso

| Acción | Cómo |
| --- | --- |
| Buscar | Escribe arriba a la izquierda (`Ctrl+F`). Busca en todo menos en las contraseñas. |
| Nuevo login / comando | Botones de abajo (`Ctrl+N` / `Ctrl+Shift+N`). |
| Copiar una contraseña | Botón de la lista o del detalle. Se borra del portapapeles a los 20 s y no entra en el historial de `Win+V` ni en la nube. |
| Generar una contraseña | **Generador**: eliges longitud (8–128), tipos de caracteres y si evitar los parecidos (`I l 1 O 0 o`). |
| Copia de seguridad | **Ajustes → Exportar una copia**. |

## Dónde están tus datos

- **La bóveda**: el `.kdbx` que elegiste, cifrado con AES-256 y Argon2id. Cada guardado es atómico y deja la versión anterior en `.kdbx.bak`.
- **La clave**: un archivo clave de KeePass de 256 bits generado al crear la bóveda. Se guarda en
  `%LOCALAPPDATA%\local-vault\clave-*.dpapi`, cifrado con DPAPI: solo tu usuario de Windows, en este PC, puede descifrarlo. Desinstalar la app no lo borra.
- **Los ajustes**: `%LOCALAPPDATA%\local-vault\settings.json` (ruta de la bóveda y segundos del portapapeles; ningún secreto).

### Copias de seguridad: haz al menos una

**Exportar una copia** guarda dos archivos juntos: `nombre.kdbx` (la bóveda) y `nombre.keyx` (su clave).

- Si reinstalas Windows, cambias de PC o se borra tu perfil, **sin la copia no hay forma de recuperar la bóveda**.
- Quien tenga los dos archivos puede abrirla. Guárdalos donde solo llegues tú, por ejemplo en un USB que guardes aparte.
- Para recuperarla, abre la app y pulsa **Abrir una bóveda**: elige el `.kdbx` y luego su `.keyx` (si este PC ya tiene su clave, no la pide).
- Para abrirla en KeePassXC: *Abrir base de datos*, deja la contraseña vacía y elige el `.keyx` como archivo clave.

## Seguridad: qué protege y qué no

Protege:

- **El archivo `.kdbx` copiado a otro sitio**: sin la clave es ilegible.
- **Otro usuario del mismo PC**: no puede descifrar tu clave DPAPI.
- **El portapapeles**: las contraseñas copiadas no van al historial ni a la nube y se borran solas.
- **El disco**: no se escribe ningún secreto en texto plano. La ventana usa WebView2 en modo incógnito, sin autocompletar ni extensiones.

No protege:

- **Tu sesión de Windows abierta**: quien la use puede abrir la bóveda (es la contrapartida de no pedir contraseña). Bloquea Windows con `Win+L` cuando te levantes.
- **Malware que se ejecute con tu usuario.**

### Red

La app no tiene ningún código de red y su página no puede conectarse a nada (la CSP solo permite la comunicación interna con la
app). Aun así, **el motor WebView2 de Microsoft abre por su cuenta conexiones HTTPS a servidores de Microsoft**. Se ha comprobado
con `scripts\check-network.ps1`, y no se pueden desactivar con opciones del navegador. Esas conexiones no llevan datos de la
bóveda, porque WebView2 nunca los recibe salvo para pintarlos en pantalla.

Herramientas incluidas:

- **Bloquear la salida de `local-vault.exe`** (PowerShell como administrador):

  ```powershell
  .\scripts\firewall.ps1 -ExePath "$env:LOCALAPPDATA\local-vault\local-vault.exe"
  ```

- **Comprobar qué conexiones abre la app y su WebView2:**

  ```powershell
  .\scripts\check-network.ps1 -ExePath "$env:LOCALAPPDATA\local-vault\local-vault.exe" -Seconds 120
  ```

## Cambios respecto al diseño (`docs/design.md`)

- **Sin contraseña maestra, bloqueo automático ni bloqueo con Windows**: decisión del usuario, por ser de uso personal. La clave vive protegida por DPAPI.
- **Generador de contraseñas**: añadido a petición del usuario.

## Compilar desde el código

Requisitos: Rust estable con MSVC, Visual Studio Build Tools (C++), Node 20+. Para las pruebas de compatibilidad, KeePassXC 2.8
(`keepassxc-cli`).

```powershell
npm ci
```

```powershell
npm test
```

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

```powershell
npx tauri build
```

El instalador queda en `src-tauri\target\release\bundle\nsis\`. Las licencias de las dependencias están en [docs/licencias.md](docs/licencias.md).
