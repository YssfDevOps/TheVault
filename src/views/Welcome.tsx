import { open, save } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { api, errorCode, errorText, type Startup } from "../api";

const KDBX = [{ name: "Bóveda KeePass", extensions: ["kdbx"] }];
const KEY = [{ name: "Archivo clave", extensions: ["keyx", "key"] }];

export const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

interface Props {
  startup: Startup;
  onOpened: () => void;
}

export function Welcome({ startup, onOpened }: Props) {
  const code = startup.problem?.code ?? "NoVault";
  const [error, setError] = useState<string | null>(
    code === "NoVault" || code === "MissingKey" ? null : errorText(startup.problem),
  );
  const [busy, setBusy] = useState(false);

  async function run(action: () => Promise<boolean>) {
    if (busy) return;
    setBusy(true);
    try {
      if (await action()) onOpened();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  const create = () =>
    run(async () => {
      const path = await save({ defaultPath: "boveda.kdbx", filters: KDBX });
      if (!path) return false;
      await api.createVault(path);
      return true;
    });

  const openExisting = () =>
    run(async () => {
      const path = await open({ multiple: false, directory: false, filters: KDBX });
      if (typeof path !== "string") return false;
      try {
        // Primero con la clave que este PC ya guarde para esa bóveda.
        await api.importVault(path, null);
        return true;
      } catch (err) {
        if (errorCode(err) !== "MissingKey") throw err;
      }
      const key = await open({ multiple: false, directory: false, filters: KEY });
      if (typeof key !== "string") return false;
      await api.importVault(path, key);
      return true;
    });

  const chooseKey = (vault: string) =>
    run(async () => {
      const key = await open({ multiple: false, directory: false, filters: KEY });
      if (typeof key !== "string") return false;
      await api.importVault(vault, key);
      return true;
    });

  const missingKey = code === "MissingKey" && startup.vaultPath;

  return (
    <main className="unlock">
      <div className="unlock-card">
        <svg className="unlock-mark" viewBox="0 0 512 512" aria-hidden="true">
          <circle cx="256" cy="256" r="132" fill="none" stroke="currentColor" strokeWidth="36" />
          <circle cx="256" cy="256" r="34" fill="currentColor" />
          <g stroke="currentColor" strokeWidth="28" strokeLinecap="round">
            <line x1="256" y1="124" x2="256" y2="176" />
            <line x1="256" y1="336" x2="256" y2="388" />
            <line x1="124" y1="256" x2="176" y2="256" />
            <line x1="336" y1="256" x2="388" y2="256" />
          </g>
        </svg>

        {missingKey ? (
          <>
            <h1>Falta la clave</h1>
            <p className="hint">
              Este PC no tiene la clave de <strong>{fileName(startup.vaultPath!)}</strong>. Elige el archivo
              .keyx que se guardó junto a la copia.
            </p>
          </>
        ) : (
          <>
            <h1>Tu bóveda</h1>
            <p className="hint">Tus logins y comandos, cifrados en este PC. Se abre sola cada vez que inicias la app.</p>
          </>
        )}

        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}

        {missingKey ? (
          <button type="button" className="primary" disabled={busy} onClick={() => chooseKey(startup.vaultPath!)}>
            Elegir archivo clave
          </button>
        ) : (
          <button type="button" className="primary" disabled={busy} onClick={create}>
            Crear bóveda
          </button>
        )}

        <p className="unlock-switch">
          {missingKey ? (
            <button type="button" className="link" disabled={busy} onClick={create}>
              Crear una bóveda nueva
            </button>
          ) : (
            <button type="button" className="link" disabled={busy} onClick={openExisting}>
              Abrir una bóveda
            </button>
          )}
        </p>
      </div>
    </main>
  );
}
