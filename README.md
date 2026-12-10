# local-vault

Una app sencilla para Windows donde guardar contraseñas de webs y comandos de consola. Todo se guarda
cifrado en un archivo KeePass (`.kdbx`) y la app se abre sin pedir contraseña.

## Empezar

1. Instala con `local-vault_0.1.0_x64-setup.exe`.
2. La primera vez, pulsa **Crear bóveda** y elige dónde guardarla.
3. Desde ese momento, la app abre la bóveda sola cada vez que la inicias.

## Uso

- **Buscar**: escribe arriba a la izquierda (`Ctrl+F`).
- **Añadir**: **Nuevo login** o **Nuevo comando** (`Ctrl+N` / `Ctrl+Shift+N`).
- **Copiar una contraseña**: con su botón. Se borra sola del portapapeles a los 20 segundos.
- **Generar una contraseña**: botón **Generador** (eliges la longitud y los caracteres).
- **Copia de seguridad**: **Ajustes → Exportar una copia**. Guarda la bóveda y su clave (`.keyx`) juntas.

## Si cambias de PC o reinstalas Windows

La clave de la bóveda vive protegida por tu cuenta de Windows. Si cambias de PC o reinstalas, necesitas una copia exportada.
Haz una de vez en cuando.

Para recuperarla, pulsa **Abrir una bóveda**, elige el `.kdbx` y luego su `.keyx`. La copia también se abre en KeePassXC: deja
la contraseña vacía y usa el `.keyx` como archivo clave.

## Compilar

Necesitas Rust, Visual Studio Build Tools (C++) y Node 20+.

```powershell
npm ci
```

```powershell
npx tauri build
```

El instalador queda en `src-tauri\target\release\bundle\nsis\`. Las licencias de las dependencias están en [docs/licencias.md](docs/licencias.md).
