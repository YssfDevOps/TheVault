import { open, save } from "@tauri-apps/plugin-dialog";
import { useRef, useState, type FormEvent } from "react";
import { api, errorCode, errorText, type Status } from "../api";

const KDBX = [{ name: "Bóveda KeePass", extensions: ["kdbx"] }];
const MIN_MASTER = 12;

export const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

const REASONS: Record<string, string> = {
  inactividad: "Se bloqueó por inactividad",
  windows: "Se bloqueó al bloquear Windows",
};

interface Props {
  status: Status;
  lockReason?: string | null;
  onUnlocked: () => void;
}

export function Unlock({ status, lockReason, onUnlocked }: Props) {
  const [mode, setMode] = useState<"open" | "create">(status.vaultExists ? "open" : "create");
  const [path, setPath] = useState<string | null>(status.vaultExists ? status.vaultPath : null);
  const [password, setPassword] = useState("");
  const [repeat, setRepeat] = useState("");
  const [keyFile, setKeyFile] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const passwordRef = useRef<HTMLInputElement>(null);

  const reason = lockReason ? REASONS[lockReason] : null;

  async function chooseExisting() {
    const chosen = await open({ multiple: false, directory: false, filters: KDBX });
    if (typeof chosen === "string") {
      setPath(chosen);
      setMode("open");
      setError(null);
    }
  }

  async function chooseNew() {
    const chosen = await save({ defaultPath: "boveda.kdbx", filters: KDBX });
    if (chosen) {
      setPath(chosen);
      setError(null);
    }
  }

  async function chooseKeyFile() {
    const chosen = await open({ multiple: false, directory: false });
    if (typeof chosen === "string") setKeyFile(chosen);
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (busy) return;
    if (!path) {
      setError(mode === "create" ? "Elige dónde guardarla" : "Elige la bóveda que quieres abrir");
      return;
    }
    if (mode === "create") {
      if ([...password].length < MIN_MASTER) {
        setError(`La contraseña maestra necesita al menos ${MIN_MASTER} caracteres`);
        return;
      }
      if (password !== repeat) {
        setError("Las contraseñas no coinciden");
        return;
      }
    }
    setBusy(true);
    setError(null);
    try {
      if (mode === "create") await api.createVault(path, password, keyFile);
      else await api.unlock(path, password, keyFile);
      setPassword("");
      setRepeat("");
      onUnlocked();
    } catch (err) {
      setError(errorText(err));
      if (errorCode(err) === "BadCredentials") {
        setPassword("");
        passwordRef.current?.focus();
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="unlock">
      <form className="unlock-card" onSubmit={submit} noValidate>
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
        <h1>{mode === "create" ? "Crear una bóveda" : "Desbloquear"}</h1>
        {reason && <p className="unlock-reason">{reason}</p>}

        {mode === "open" ? (
          <p className="unlock-file">
            <span>{path ? fileName(path) : "Ninguna bóveda elegida"}</span>
            <button type="button" className="link" onClick={chooseExisting}>
              Abrir otra bóveda
            </button>
          </p>
        ) : (
          <p className="unlock-file">
            <span>{path ? fileName(path) : "Todavía no has elegido dónde guardarla"}</span>
            <button type="button" className="link" onClick={chooseNew}>
              Elegir dónde guardarla
            </button>
          </p>
        )}

        <label className="field">
          <span>Contraseña maestra</span>
          <input
            ref={passwordRef}
            type="password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            autoFocus
            autoComplete="off"
            spellCheck={false}
          />
        </label>
        {mode === "create" && (
          <>
            <label className="field">
              <span>Repite la contraseña</span>
              <input
                type="password"
                value={repeat}
                onChange={(e) => setRepeat(e.target.value)}
                autoComplete="off"
                spellCheck={false}
              />
            </label>
            <p className="hint">
              Al menos {MIN_MASTER} caracteres. Si la olvidas, nadie puede recuperar la bóveda.
            </p>
          </>
        )}

        <p className="unlock-keyfile">
          {keyFile ? (
            <>
              Archivo clave: <span>{fileName(keyFile)}</span>
              <button type="button" className="link" onClick={() => setKeyFile(null)}>
                Quitar
              </button>
            </>
          ) : (
            <button type="button" className="link" onClick={chooseKeyFile}>
              Usar también un archivo clave
            </button>
          )}
        </p>

        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}

        <button type="submit" className="primary" disabled={busy}>
          {busy ? "Abriendo…" : mode === "create" ? "Crear bóveda" : "Desbloquear"}
        </button>

        <p className="unlock-switch">
          {mode === "open" ? (
            <button type="button" className="link" onClick={() => { setMode("create"); setPath(null); setError(null); }}>
              Crear una bóveda nueva
            </button>
          ) : (
            <button type="button" className="link" onClick={chooseExisting}>
              Ya tengo una bóveda
            </button>
          )}
        </p>
      </form>
    </main>
  );
}
