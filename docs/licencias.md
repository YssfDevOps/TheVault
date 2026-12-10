# Licencias de las dependencias directas

local-vault se distribuye bajo Apache-2.0 (ver `LICENSE`). Todas sus dependencias directas usan licencias permisivas compatibles.

## Rust (`src-tauri/Cargo.toml`)

| Crate | Versión | Licencia | Para qué |
| --- | --- | --- | --- |
| keepass | 0.18.7 | MIT | Leer y escribir KDBX 4 |
| rust-argon2 | 3.0.0 | MIT / Apache-2.0 | Parámetros Argon2id de la bóveda |
| secrecy | 0.10.3 | Apache-2.0 OR MIT | Secretos en memoria |
| zeroize | 1.9.2 | Apache-2.0 OR MIT | Borrado de memoria |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | Detectar cambios externos; hash del archivo clave |
| getrandom | 0.4.4 | MIT OR Apache-2.0 | Aleatoriedad del sistema |
| hex | 0.4.3 | MIT OR Apache-2.0 | Formato del archivo clave |
| windows | 0.101.0 | MIT OR Apache-2.0 | Portapapeles y DPAPI |
| tauri | 2.13.0 | Apache-2.0 OR MIT | Ventana y puente con la interfaz |
| tauri-build | 2.8.0 | Apache-2.0 OR MIT | Compilación |
| tauri-plugin-dialog | 2.9.0 | Apache-2.0 OR MIT | Diálogos de archivo |
| tauri-plugin-single-instance | 2.5.5 | Apache-2.0 OR MIT | Una sola instancia |
| serde, serde_json | 1.0.230, 1.0.157 | MIT OR Apache-2.0 | Ajustes y comandos |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | Errores |
| uuid | 1.29.3 | Apache-2.0 OR MIT | Identificadores de entradas |
| tempfile *(pruebas)* | 3.27.0 | MIT OR Apache-2.0 | Carpetas temporales en pruebas |

## Interfaz (`package.json`)

| Paquete | Versión | Licencia |
| --- | --- | --- |
| react, react-dom | 19.3.1 | MIT |
| @tauri-apps/api | 2.13.0 | Apache-2.0 OR MIT |
| @tauri-apps/plugin-dialog | 2.9.0 | MIT OR Apache-2.0 |
| @tauri-apps/cli *(desarrollo)* | 2.13.0 | Apache-2.0 OR MIT |
| vite *(desarrollo)* | 8.4.2 | MIT |
| @vitejs/plugin-react *(desarrollo)* | 6.3.1 | MIT |
| typescript *(desarrollo)* | 7.0.2 | Apache-2.0 |
| vitest *(desarrollo)* | 5.1.2 | MIT |
| jsdom *(desarrollo)* | 31.1.0 | MIT |
| @testing-library/react, user-event, jest-dom *(desarrollo)* | 16.3.3, 14.6.15, 8.0.0 | MIT |
| @types/react, @types/react-dom *(desarrollo)* | 19.3.3, 19.3.0 | MIT |

## Herramientas externas (no se distribuyen)

| Herramienta | Licencia | Uso |
| --- | --- | --- |
| KeePassXC 2.8.0 (`keepassxc-cli`) | GPL-2.0 / GPL-3.0 | Solo en las pruebas de compatibilidad (`src-tauri/tests/interop.rs`) |
| Microsoft Edge WebView2 | Propietaria (Microsoft) | Motor de la ventana; viene con Windows 11, el instalador no lo incluye |
