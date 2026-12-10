import { ask } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { api, errorCode, errorText, type EntryInput } from "../api";

/** Guardar, borrar y el caso de conflicto, comunes a los dos formularios. */
export function useEntryForm(
  id: string | undefined,
  onDone: (id: string | null) => void,
  onReloaded?: () => void,
) {
  const [error, setError] = useState<string | null>(null);
  const [conflict, setConflict] = useState(false);
  const [info, setInfo] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function run(action: () => Promise<void>) {
    if (busy) return;
    setBusy(true);
    setError(null);
    setInfo(null);
    try {
      await action();
    } catch (err) {
      setConflict(errorCode(err) === "Conflict");
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  const save = (input: EntryInput) =>
    run(async () => {
      if (id) {
        await api.updateEntry(id, input);
        onDone(id);
      } else {
        onDone(await api.addEntry(input));
      }
    });

  const remove = (title: string) =>
    run(async () => {
      if (!id) return;
      const sure = await ask(`¿Borrar «${title}»? No se puede deshacer.`, {
        title: "Borrar entrada",
        kind: "warning",
        okLabel: "Borrar",
        cancelLabel: "Cancelar",
      });
      if (!sure) return;
      await api.deleteEntry(id);
      onDone(null);
    });

  const reload = () =>
    run(async () => {
      await api.reloadVault();
      onReloaded?.();
      setConflict(false);
      setInfo("Bóveda recargada. Guarda de nuevo para aplicar tus cambios.");
    });

  return { error, conflict, info, busy, save, remove, reload };
}
