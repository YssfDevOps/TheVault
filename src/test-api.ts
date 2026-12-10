// Doble de `api` para las pruebas de interfaz.
import { vi } from "vitest";
import type { EntrySummary } from "./api";

export const listeners: Record<string, ((p?: unknown) => void)[]> = {};

export function emit(event: "clipboard-cleared", payload?: unknown) {
  for (const f of listeners[event] ?? []) f(payload);
}

export const mockApi = {
  status: vi.fn(),
  createVault: vi.fn(),
  importVault: vi.fn(),
  search: vi.fn(),
  getEntry: vi.fn(),
  addEntry: vi.fn(),
  updateEntry: vi.fn(),
  deleteEntry: vi.fn(),
  reloadVault: vi.fn(),
  exportVault: vi.fn(),
  copyPassword: vi.fn(),
  copyGenerated: vi.fn(),
  copyUsername: vi.fn(),
  copyCommand: vi.fn(),
  generatePassword: vi.fn(),
  getSettings: vi.fn(),
  setSettings: vi.fn(),
  onClipboardCleared: vi.fn(async (f: () => void) => {
    (listeners["clipboard-cleared"] ??= []).push(f);
    return () => {};
  }),
};

export function resetApi() {
  for (const k of Object.keys(listeners)) delete listeners[k];
  for (const f of Object.values(mockApi)) f.mockReset();
  mockApi.onClipboardCleared.mockImplementation(async (f: () => void) => {
    (listeners["clipboard-cleared"] ??= []).push(f);
    return () => {};
  });
  mockApi.search.mockResolvedValue([]);
  mockApi.getSettings.mockResolvedValue({ vaultPath: "C:\\v.kdbx", clipboardSeconds: 20 });
  mockApi.generatePassword.mockResolvedValue({ password: "Gen3rada!Segura#2026", entropyBits: 129.2 });
}

export const LOGIN: EntrySummary = {
  id: "l1",
  kind: "login",
  title: "github.com",
  subtitle: "yo@correo.es",
  tags: [],
  interpreter: null,
};

export const COMMAND: EntrySummary = {
  id: "c1",
  kind: "command",
  title: "Limpiar caché DNS",
  subtitle: "Cuando falla la red",
  tags: ["red"],
  interpreter: "PowerShell",
};
