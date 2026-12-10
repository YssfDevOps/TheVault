import { useCallback, useEffect, useState } from "react";
import { api, type Startup } from "./api";
import { VaultList } from "./views/VaultList";
import { Welcome } from "./views/Welcome";

export function App() {
  const [startup, setStartup] = useState<Startup | null>(null);
  // La bóveda se abre sola con la clave que este PC guarda protegida por Windows.
  const refresh = useCallback(async () => setStartup(await api.status()), []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  if (!startup) return null;
  if (!startup.open) return <Welcome startup={startup} onOpened={() => void refresh()} />;
  return <VaultList />;
}
