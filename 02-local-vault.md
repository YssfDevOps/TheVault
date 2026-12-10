# local-vault: diseño

## Intención
Una app local para Windows 11 donde el usuario guarda (1) contraseñas de webs junto con el email o usuario que usa en cada una, y (2) comandos de consola que a veces olvida, para copiarlos y ejecutarlos con un clic. Todo cifrado, sin internet. El usuario quiere saber a qué sitio pertenece cada contraseña y tener los comandos siempre a mano.

## Objetivos
- Entradas de tipo **login**: sitio, URL, usuario/email, contraseña, notas.
- Entradas de tipo **comando**: título, comando, intérprete (PowerShell, cmd, bash), etiquetas, descripción. Copiar con un clic.
- Búsqueda rápida por texto y etiquetas.
- Generador de contraseñas.
- Bloqueo automático por inactividad.
- Funcionar sin ningún acceso a red.

## No-objetivos
Autorrelleno en el navegador, sincronización, app móvil, compartir entre personas, recuperar contraseñas olvidadas de las webs.

## Anti-objetivos
- Criptografía escrita a mano.
- Cualquier texto en claro en disco (incluidos archivos temporales y registros).
- Cualquier conexión de red.

## Decisiones tomadas (calls del diseñador)
- **Formato y cifrado:** archivo KDBX 4 (formato de KeePass) con una librería ya auditada, por ejemplo el crate `keepass` de Rust, con Argon2 para derivar la clave. Se puede abrir el mismo archivo con KeePassXC como copia de seguridad y salida de emergencia.
- **Comandos dentro del mismo archivo cifrado:** grupo `Comandos` en el KDBX, porque pueden contener tokens o rutas sensibles.
- **Desbloqueo:** contraseña maestra, con archivo clave opcional.
- **Portapapeles:** al copiar una contraseña, se excluye del historial del portapapeles de Windows y se borra a los 20 s (valor ajustable). Los comandos no se borran.
- **Shell:** Tauri 2 (Rust + TypeScript/React) con capacidades de red desactivadas, más regla de firewall de salida para el ejecutable.
- **Copias de seguridad:** exportación manual del archivo cifrado a una carpeta que elija el usuario; no hay copias automáticas fuera del PC.
- **Proceso aparte** de `local-toolbox`, a propósito: una app pequeña y con pocas dependencias expone menos superficie a ataques.

## Queda a criterio del constructor
Diseño visual, atajos de teclado, estructura interna, cuánto tiempo de bloqueo por defecto, política de la contraseña maestra.

## Preguntas abiertas
- Ninguna pendiente. El usuario decidió que quiere la app propia que reúna contraseñas y comandos (KeePassXC queda solo como copia de seguridad posible porque el archivo es compatible).
