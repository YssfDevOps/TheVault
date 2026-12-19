# Licencias de las dependencias directas

The Vault se distribuye bajo Apache-2.0 (ver `LICENSE`).

## Interfaz: Slint

La interfaz usa [Slint](https://slint.dev) 1.19 bajo su **Royalty-free License 2.0**, gratuita para aplicaciones de
escritorio a cambio de atribución visible. La atribución aparece en el README y en **Ajustes** («Hecho con Slint»).

## Crates de Rust (`Cargo.toml`)

| Crate | Versión | Licencia | Para qué |
| --- | --- | --- | --- |
| slint, slint-build | 1.19.1 | Slint Royalty-free 2.0 (o GPL-3.0) | Interfaz nativa |
| rfd | 0.18.0 | MIT | Diálogos de archivo nativos |
| keepass | 0.18.7 | MIT | Leer y escribir KDBX 4 |
| rust-argon2 | 3.0.0 | MIT / Apache-2.0 | Parámetros Argon2id de la bóveda |
| secrecy | 0.10.3 | Apache-2.0 OR MIT | Secretos en memoria |
| zeroize | 1.9.2 | Apache-2.0 OR MIT | Borrado de memoria |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | Detectar cambios externos; hash del archivo clave |
| getrandom | 0.4.4 | MIT OR Apache-2.0 | Aleatoriedad del sistema |
| hex | 0.4.3 | MIT OR Apache-2.0 | Formato del archivo clave |
| windows | 0.101.0 | MIT OR Apache-2.0 | Portapapeles, DPAPI, instancia única, abrir enlaces, barra de título oscura y acceso directo del menú Inicio |
| chrono | 0.4.46 | MIT OR Apache-2.0 | Fechas de caducidad y de modificación (ya la usa keepass) |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib | Ventana nativa para la barra de título oscura |
| serde, serde_json | 1.0.230, 1.0.157 | MIT OR Apache-2.0 | Ajustes |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | Errores |
| uuid | 1.29.3 | Apache-2.0 OR MIT | Identificadores de entradas |
| embed-resource *(compilación)* | 3.0.12 | MIT | Icono del ejecutable |
| tempfile, png *(pruebas)* | 3.27.0, 0.17.16 | MIT OR Apache-2.0 | Pruebas y capturas |
| i-slint-backend-testing *(pruebas)* | 1.19.1 | Slint Royalty-free 2.0 (o GPL-3.0) | Prueba de extremo a extremo (`examples/e2e.rs`) |
| resvg *(herramienta)* | 0.49.0 | Apache-2.0 OR MIT | Generar `icon.ico` desde `icon.svg` (`examples/icon.rs`) |

## Herramientas externas (no se distribuyen)

| Herramienta | Licencia | Uso |
| --- | --- | --- |
| KeePassXC 2.8 (`keepassxc-cli`) | GPL-2.0 / GPL-3.0 | Solo en las pruebas de compatibilidad (`tests/interop.rs`) |
