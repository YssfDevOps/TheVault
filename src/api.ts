// Única puerta de la interfaz hacia Rust. Ningún otro archivo llama a `invoke`.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Interpreter = "PowerShell" | "Cmd" | "Bash";
export type EntryKind = "login" | "command";

export interface LoginInput {
  site: string;
  url: string;
  username: string;
  password: string;
  notes: string;
}

export interface CommandInput {
  title: string;
  command: string;
  interpreter: Interpreter;
  tags: string[];
  description: string;
}

export type EntryInput = ({ kind: "login" } & LoginInput) | ({ kind: "command" } & CommandInput);

export interface EntrySummary {
  id: string;
  kind: EntryKind;
  title: string;
  subtitle: string;
  tags: string[];
  interpreter: Interpreter | null;
}

export interface Status {
  unlocked: boolean;
  vaultPath: string | null;
  vaultExists: boolean;
}

export interface Settings {
  vaultPath: string | null;
  lockMinutes: number;
  clipboardSeconds: number;
}

export interface GeneratorOptions {
  length: number;
  upper: boolean;
  lower: boolean;
  digits: boolean;
  symbols: boolean;
  excludeSimilar: boolean;
}

export interface Generated {
  password: string;
  entropyBits: number;
}

export type ErrorCode =
  | "BadCredentials"
  | "WeakPassword"
  | "Corrupt"
  | "Unsupported"
  | "Conflict"
  | "Locked"
  | "NotFound"
  | "Invalid"
  | "Io";

/** Error tal como lo envía Rust: `{ code, message }`. */
export interface VaultError {
  code: ErrorCode;
  message?: string;
}

const MESSAGES: Record<ErrorCode, string> = {
  BadCredentials: "Contraseña o archivo clave incorrectos",
  WeakPassword: "La contraseña maestra necesita al menos 12 caracteres",
  Corrupt: "El archivo está dañado o no es una bóveda",
  Unsupported: "Solo se admiten bóvedas KDBX 4",
  Conflict: "La bóveda ha cambiado en el disco",
  Locked: "La bóveda está bloqueada",
  NotFound: "La entrada ya no existe",
  Invalid: "Revisa los datos",
  Io: "No se pudo acceder al archivo",
};

export function errorCode(e: unknown): ErrorCode | null {
  return typeof e === "object" && e !== null && "code" in e ? (e as VaultError).code : null;
}

export function errorText(e: unknown): string {
  const code = errorCode(e);
  if (!code) return "Algo ha fallado. Inténtalo de nuevo.";
  return (e as VaultError).message ?? MESSAGES[code];
}

export const DEFAULT_GENERATOR: GeneratorOptions = {
  length: 20,
  upper: true,
  lower: true,
  digits: true,
  symbols: true,
  excludeSimilar: false,
};

export const api = {
  status: () => invoke<Status>("status"),
  createVault: (path: string, password: string, keyFile: string | null) =>
    invoke<void>("create_vault", { path, password, keyFile }),
  unlock: (path: string, password: string, keyFile: string | null) =>
    invoke<void>("unlock", { path, password, keyFile }),
  lock: () => invoke<void>("lock"),
  touch: () => invoke<void>("touch"),
  search: (query: string) => invoke<EntrySummary[]>("search", { query }),
  getEntry: (id: string) => invoke<EntryInput>("get_entry", { id }),
  addEntry: (input: EntryInput) => invoke<string>("add_entry", { input }),
  updateEntry: (id: string, input: EntryInput) => invoke<void>("update_entry", { id, input }),
  deleteEntry: (id: string) => invoke<void>("delete_entry", { id }),
  reloadVault: () => invoke<void>("reload_vault"),
  exportVault: (dest: string) => invoke<void>("export_vault", { dest }),
  copyPassword: (id: string) => invoke<number>("copy_password", { id }),
  copyGenerated: (password: string) => invoke<number>("copy_generated", { password }),
  copyUsername: (id: string) => invoke<void>("copy_username", { id }),
  copyCommand: (id: string) => invoke<void>("copy_command", { id }),
  generatePassword: (options: GeneratorOptions) => invoke<Generated>("generate_password", { options }),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<void>("set_settings", { settings }),
  onLocked: (f: (reason: string) => void): Promise<UnlistenFn> =>
    listen<string>("vault-locked", (e) => f(e.payload)),
  onClipboardCleared: (f: () => void): Promise<UnlistenFn> => listen("clipboard-cleared", () => f()),
};

/** Fortaleza para mostrar, a partir de los bits de entropía. */
export function strength(bits: number): { label: string; level: 1 | 2 | 3 | 4 } {
  if (bits < 50) return { label: "Débil", level: 1 };
  if (bits < 75) return { label: "Aceptable", level: 2 };
  if (bits < 100) return { label: "Fuerte", level: 3 };
  return { label: "Muy fuerte", level: 4 };
}
