import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Status } from "./api";
import { Unlock } from "./views/Unlock";
import { VaultList } from "./views/VaultList";

const TOUCH_EVERY_MS = 10_000;

export function App() {
  const [status, setStatus] = useState<Status | null>(null);
  const [lockReason, setLockReason] = useState<string | null>(null);
  // Cambiar la clave desmonta todas las vistas: no queda ningún secreto en pantalla.
  const [epoch, setEpoch] = useState(0);
  const lastTouch = useRef(0);
  const unlocked = !!status?.unlocked;

  const refresh = useCallback(async () => setStatus(await api.status()), []);

  const locked = useCallback(
    (reason: string | null) => {
      setLockReason(reason);
      setStatus((s) => (s ? { ...s, unlocked: false } : s));
      setEpoch((e) => e + 1);
      void refresh();
    },
    [refresh],
  );

  useEffect(() => {
    void refresh();
    const p = api.onLocked((reason) => locked(reason === "manual" ? null : reason));
    return () => void p.then((off) => off());
  }, [refresh, locked]);

  const lockNow = useCallback(async () => {
    await api.lock();
    locked(null);
  }, [locked]);

  useEffect(() => {
    if (!unlocked) return;
    // La actividad del usuario aplaza el bloqueo automático.
    function activity() {
      const now = Date.now();
      if (now - lastTouch.current > TOUCH_EVERY_MS) {
        lastTouch.current = now;
        void api.touch();
      }
    }
    function onKey(e: KeyboardEvent) {
      if (e.ctrlKey && !e.altKey && e.key.toLowerCase() === "l") {
        e.preventDefault();
        void lockNow();
      }
    }
    window.addEventListener("keydown", activity);
    window.addEventListener("pointerdown", activity);
    window.addEventListener("wheel", activity, { passive: true });
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", activity);
      window.removeEventListener("pointerdown", activity);
      window.removeEventListener("wheel", activity);
      window.removeEventListener("keydown", onKey);
    };
  }, [unlocked, lockNow]);

  if (!status) return null;
  if (!status.unlocked) {
    return (
      <Unlock
        key={epoch}
        status={status}
        lockReason={lockReason}
        onUnlocked={() => {
          setLockReason(null);
          void refresh();
        }}
      />
    );
  }
  return <VaultList key={epoch} onLock={() => void lockNow()} />;
}
