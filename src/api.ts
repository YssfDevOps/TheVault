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

/** Estado al arrancar: la bóveda abierta, o por qué no se pudo abrir sola. */
export interface Startup {
  open: boolean;
  vaultPath: string | null;
  problem: VaultError | null;
}

/** Copia exportada: la bóveda y su archivo clave. */
export interface Backup {
  vault: string;
  key: string;
}

export interface Settings {
  vaultPath: string | null;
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
  | "Corrupt"
  | "Unsupported"
  | "Conflict"
  | "Locked"
  | "NoVault"
  | "MissingKey"
  | "NotFound"
  | "Invalid"
  | "Io";

/** Error tal como lo envía Rust: `{ code, message }`. */
export interface VaultError {
  code: ErrorCode;
  message?: string;
}

const MESSAGES: Record<ErrorCode, string> = {
  BadCredentials: "Ese archivo clave no abre esta bóveda",
  Corrupt: "El archivo está dañado o no es una bóveda",
  Unsupported: "Solo se admiten bóvedas KDBX 4",
  Conflict: "La bóveda ha cambiado en el disco",
  Locked: "La bóveda no está abierta",
  NoVault: "Todavía no hay ninguna bóveda",
  MissingKey: "Este PC no tiene la clave de esa bóveda",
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
  status: () => invoke<Startup>("status"),
  createVault: (path: string) => invoke<void>("create_vault", { path }),
  importVault: (path: string, keyFile: string | null) => invoke<void>("import_vault", { path, keyFile }),
  search: (query: string) => invoke<EntrySummary[]>("search", { query }),
  getEntry: (id: string) => invoke<EntryInput>("get_entry", { id }),
  addEntry: (input: EntryInput) => invoke<string>("add_entry", { input }),
  updateEntry: (id: string, input: EntryInput) => invoke<void>("update_entry", { id, input }),
  deleteEntry: (id: string) => invoke<void>("delete_entry", { id }),
  reloadVault: () => invoke<void>("reload_vault"),
  exportVault: (dest: string) => invoke<Backup>("export_vault", { dest }),
  copyPassword: (id: string) => invoke<number>("copy_password", { id }),
  copyGenerated: (password: string) => invoke<number>("copy_generated", { password }),
  copyUsername: (id: string) => invoke<void>("copy_username", { id }),
  copyCommand: (id: string) => invoke<void>("copy_command", { id }),
  generatePassword: (options: GeneratorOptions) => invoke<Generated>("generate_password", { options }),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<void>("set_settings", { settings }),
  onClipboardCleared: (f: () => void): Promise<UnlistenFn> => listen("clipboard-cleared", () => f()),
};

/** Fortaleza para mostrar, a partir de los bits de entropía. */
export function strength(bits: number): { label: string; level: 1 | 2 | 3 | 4 } {
  if (bits < 50) return { label: "Débil", level: 1 };
  if (bits < 75) return { label: "Aceptable", level: 2 };
  if (bits < 100) return { label: "Fuerte", level: 3 };
  return { label: "Muy fuerte", level: 4 };
}
