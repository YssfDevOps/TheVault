import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useState, type FormEvent } from "react";
import { api, errorText, type Settings } from "../api";
import { fileName } from "./Unlock";

export function SettingsDialog({ onClose }: { onClose: () => void }) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);

  useEffect(() => {
    api.getSettings().then(setSettings, (err) => setError(errorText(err)));
  }, []);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!settings) return;
    try {
      await api.setSettings(settings);
      onClose();
    } catch (err) {
      setError(errorText(err));
    }
  }

  async function exportCopy() {
    const base = settings?.vaultPath ? fileName(settings.vaultPath).replace(/\.kdbx$/i, "") : "boveda";
    const date = new Date().toISOString().slice(0, 10);
    const dest = await save({ defaultPath: `${base}-copia-${date}.kdbx`, filters: [{ name: "Bóveda KeePass", extensions: ["kdbx"] }] });
    if (!dest) return;
    try {
      await api.exportVault(dest);
      setInfo(`Copia guardada en ${dest}. Se abre con la misma contraseña maestra.`);
      setError(null);
    } catch (err) {
      setError(errorText(err));
    }
  }

  return (
    <div className="overlay" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <form
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="settings-title"
        onSubmit={submit}
        onKeyDown={(e) => e.key === "Escape" && onClose()}
      >
        <h2 id="settings-title">Ajustes</h2>
        {settings && (
          <>
            <label className="field">
              <span>Bloquear tras estos minutos sin usarla</span>
              <input
                type="number"
                min={1}
                max={60}
                value={settings.lockMinutes}
                onChange={(e) => setSettings({ ...settings, lockMinutes: Number(e.target.value) })}
              />
            </label>
            <label className="field">
              <span>Borrar del portapapeles las contraseñas copiadas tras estos segundos</span>
              <input
                type="number"
                min={5}
                max={120}
                value={settings.clipboardSeconds}
                onChange={(e) => setSettings({ ...settings, clipboardSeconds: Number(e.target.value) })}
              />
            </label>
            <div className="field">
              <span>Copia de seguridad</span>
              <p className="hint">Guarda una copia cifrada donde quieras, por ejemplo en un USB. Sigue cifrada con tu contraseña maestra.</p>
              <button type="button" onClick={exportCopy}>
                Exportar una copia
              </button>
            </div>
            {settings.vaultPath && <p className="hint">Bóveda abierta: {settings.vaultPath}</p>}
          </>
        )}
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {info && <p className="ok">{info}</p>}
        <div className="actions">
          <button type="submit" className="primary" disabled={!settings}>
            Guardar
          </button>
          <button type="button" className="ghost" onClick={onClose}>
            Cancelar
          </button>
        </div>
      </form>
    </div>
  );
}
