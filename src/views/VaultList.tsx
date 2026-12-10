import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorText, type CommandInput, type EntryInput, type EntryKind, type EntrySummary, type LoginInput } from "../api";
import { CommandForm } from "./CommandForm";
import { Generator } from "./Generator";
import { LoginForm } from "./LoginForm";
import { SettingsDialog } from "./Settings";

type Filter = "all" | EntryKind;
type Mode =
  | { type: "view" }
  | { type: "new"; kind: EntryKind }
  | { type: "edit"; id: string; input: EntryInput };

type Notice =
  | { type: "text"; text: string; error?: boolean }
  | { type: "countdown"; until: number; total: number };

const FILTERS: { key: Filter; label: string }[] = [
  { key: "all", label: "Todo" },
  { key: "login", label: "Logins" },
  { key: "command", label: "Comandos" },
];

interface Props {
  onLock?: () => void;
}

export function VaultList({ onLock }: Props) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [entries, setEntries] = useState<EntrySummary[] | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [mode, setMode] = useState<Mode>({ type: "view" });
  const [notice, setNotice] = useState<Notice | null>(null);
  const [dialog, setDialog] = useState<"generator" | "settings" | null>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const request = useRef(0);

  const load = useCallback(async (q: string) => {
    const n = ++request.current;
    try {
      const found = await api.search(q);
      if (n === request.current) setEntries(found);
    } catch (err) {
      setNotice({ type: "text", text: errorText(err), error: true });
    }
  }, []);

  useEffect(() => {
    void load(query);
  }, [query, load]);

  useEffect(() => {
    const p = api.onClipboardCleared(() => setNotice({ type: "text", text: "Portapapeles borrado" }));
    return () => void p.then((off) => off());
  }, []);

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (!e.ctrlKey || e.altKey || dialog) return;
      const key = e.key.toLowerCase();
      if (key === "f") {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      } else if (key === "n") {
        e.preventDefault();
        setMode({ type: "new", kind: e.shiftKey ? "command" : "login" });
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dialog]);

  const visible = (entries ?? []).filter((e) => filter === "all" || e.kind === filter);

  async function copy(entry: EntrySummary, what: "password" | "username" | "command") {
    try {
      if (what === "password") {
        const seconds = await api.copyPassword(entry.id);
        setNotice({ type: "countdown", until: Date.now() + seconds * 1000, total: seconds });
      } else if (what === "username") {
        await api.copyUsername(entry.id);
        setNotice({ type: "text", text: "Usuario copiado" });
      } else {
        await api.copyCommand(entry.id);
        setNotice({ type: "text", text: "Comando copiado" });
      }
    } catch (err) {
      setNotice({ type: "text", text: errorText(err), error: true });
    }
  }

  async function startEdit(id: string) {
    try {
      setMode({ type: "edit", id, input: await api.getEntry(id) });
    } catch (err) {
      setNotice({ type: "text", text: errorText(err), error: true });
    }
  }

  function done(id: string | null) {
    setMode({ type: "view" });
    setSelected(id);
    void load(query);
  }

  const cancel = () => setMode({ type: "view" });
  const selectedEntry = visible.find((e) => e.id === selected) ?? null;

  function onListKey(e: React.KeyboardEvent, entry: EntrySummary) {
    if (e.key === "Enter" && e.ctrlKey) {
      e.preventDefault();
      void copy(entry, entry.kind === "login" ? "password" : "command");
    }
  }

  return (
    <div className="vault">
      <aside className="sidebar">
        <input
          ref={searchRef}
          type="search"
          className="search"
          placeholder="Buscar (Ctrl+F)"
          aria-label="Buscar"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          spellCheck={false}
        />
        <div className="tabs" role="tablist" aria-label="Tipo de entrada">
          {FILTERS.map((f) => (
            <button
              key={f.key}
              type="button"
              role="tab"
              aria-selected={filter === f.key}
              onClick={() => setFilter(f.key)}
            >
              {f.label}
            </button>
          ))}
        </div>

        {entries && entries.length === 0 && !query ? (
          <div className="empty">
            <p className="empty-title">Tu bóveda está vacía</p>
            <p>Guarda tu primer login o ese comando que siempre tienes que buscar.</p>
          </div>
        ) : entries && visible.length === 0 ? (
          <div className="empty">
            <p>No hay nada que coincida con «{query}».</p>
          </div>
        ) : null}

        <ul className="entries" aria-label="Entradas">
          {visible.map((entry) => (
            <li key={entry.id} className={entry.id === selected ? "selected" : undefined}>
              <button
                type="button"
                className="entry-main"
                aria-current={entry.id === selected}
                onClick={() => {
                  setSelected(entry.id);
                  setMode({ type: "view" });
                }}
                onKeyDown={(e) => onListKey(e, entry)}
              >
                <span className={`kind kind-${entry.kind}`} aria-hidden="true">
                  {entry.kind === "login" ? "•••" : ">_"}
                </span>
                <span className="entry-text">
                  <span className="entry-title">{entry.title}</span>
                  {entry.subtitle && <span className="entry-sub">{entry.subtitle}</span>}
                </span>
              </button>
              <button
                type="button"
                className="quick-copy"
                onClick={() => void copy(entry, entry.kind === "login" ? "password" : "command")}
              >
                {entry.kind === "login" ? "Copiar contraseña" : "Copiar comando"}
              </button>
            </li>
          ))}
        </ul>

        <div className="new-buttons">
          <button type="button" onClick={() => setMode({ type: "new", kind: "login" })}>
            Nuevo login
          </button>
          <button type="button" onClick={() => setMode({ type: "new", kind: "command" })}>
            Nuevo comando
          </button>
        </div>
      </aside>

      <div className="main">
        <header className="topbar">
          <button type="button" onClick={() => setDialog("generator")}>
            Generador
          </button>
          <button type="button" onClick={() => setDialog("settings")}>
            Ajustes
          </button>
          <button type="button" className="lock" onClick={onLock}>
            Bloquear
          </button>
        </header>

        <div className="pane">
          {mode.type === "new" && mode.kind === "login" && <LoginForm onDone={done} onCancel={cancel} />}
          {mode.type === "new" && mode.kind === "command" && <CommandForm onDone={done} onCancel={cancel} />}
          {mode.type === "edit" && mode.input.kind === "login" && (
            <LoginForm id={mode.id} initial={stripKind(mode.input)} onDone={done} onCancel={cancel} />
          )}
          {mode.type === "edit" && mode.input.kind === "command" && (
            <CommandForm id={mode.id} initial={stripKind(mode.input)} onDone={done} onCancel={cancel} />
          )}
          {mode.type === "view" && selectedEntry && (
            <Detail key={selectedEntry.id} entry={selectedEntry} onCopy={copy} onEdit={() => void startEdit(selectedEntry.id)} />
          )}
          {mode.type === "view" && !selectedEntry && entries && entries.length > 0 && (
            <p className="pane-hint">Elige una entrada para ver sus datos, o usa Copiar directamente desde la lista.</p>
          )}
        </div>

        <NoticeBar notice={notice} />
      </div>

      {dialog === "generator" && <Generator onClose={() => setDialog(null)} />}
      {dialog === "settings" && <SettingsDialog onClose={() => setDialog(null)} />}
    </div>
  );
}

function stripKind<T extends EntryInput>(input: T): Omit<T, "kind"> {
  const { kind: _kind, ...rest } = input;
  return rest;
}

interface DetailProps {
  entry: EntrySummary;
  onCopy: (entry: EntrySummary, what: "password" | "username" | "command") => void;
  onEdit: () => void;
}

function Detail({ entry, onCopy, onEdit }: DetailProps) {
  const [data, setData] = useState<EntryInput | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [shown, setShown] = useState(false);

  useEffect(() => {
    api.getEntry(entry.id).then(setData, (err) => setError(errorText(err)));
  }, [entry.id]);

  const headingId = `detail-${entry.id}`;
  return (
    <section className="detail" role="region" aria-labelledby={headingId}>
      <header>
        <h2 id={headingId}>{entry.title}</h2>
        <button type="button" onClick={onEdit}>
          Editar
        </button>
      </header>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {data?.kind === "login" && <LoginDetail data={data} shown={shown} onToggle={() => setShown((s) => !s)} onCopy={(w) => onCopy(entry, w)} />}
      {data?.kind === "command" && <CommandDetail data={data} onCopy={() => onCopy(entry, "command")} />}
    </section>
  );
}

function LoginDetail({
  data,
  shown,
  onToggle,
  onCopy,
}: {
  data: LoginInput;
  shown: boolean;
  onToggle: () => void;
  onCopy: (what: "password" | "username") => void;
}) {
  return (
    <dl className="facts">
      <div>
        <dt>Usuario</dt>
        <dd>
          <span>{data.username || "—"}</span>
          {data.username && (
            <button type="button" onClick={() => onCopy("username")}>
              Copiar usuario
            </button>
          )}
        </dd>
      </div>
      <div>
        <dt>Contraseña</dt>
        <dd>
          <span className="mono secret">{shown ? data.password : "••••••••••••"}</span>
          <button type="button" onClick={onToggle}>
            {shown ? "Ocultar" : "Mostrar"}
          </button>
          <button type="button" className="primary" onClick={() => onCopy("password")}>
            Copiar
          </button>
        </dd>
      </div>
      {data.url && (
        <div>
          <dt>URL</dt>
          <dd>
            <span className="url">{data.url}</span>
          </dd>
        </div>
      )}
      {data.notes && (
        <div>
          <dt>Notas</dt>
          <dd className="notes">{data.notes}</dd>
        </div>
      )}
    </dl>
  );
}

function CommandDetail({ data, onCopy }: { data: CommandInput; onCopy: () => void }) {
  return (
    <div className="command-detail">
      <div className="terminal-block">
        <div className="terminal-head">
          <span className="badge">{data.interpreter}</span>
          <button type="button" className="primary" onClick={onCopy}>
            Copiar comando
          </button>
        </div>
        <pre className="mono">{data.command}</pre>
      </div>
      {data.description && <p className="notes">{data.description}</p>}
      {data.tags.length > 0 && (
        <ul className="tags" aria-label="Etiquetas">
          {data.tags.map((t) => (
            <li key={t}>{t}</li>
          ))}
        </ul>
      )}
    </div>
  );
}

function NoticeBar({ notice }: { notice: Notice | null }) {
  // El intervalo solo fuerza a repintar; la hora se lee al pintar.
  const [, setTick] = useState(0);
  const counting = notice?.type === "countdown";
  useEffect(() => {
    if (!counting) return;
    const t = window.setInterval(() => setTick((n) => n + 1), 250);
    return () => window.clearInterval(t);
  }, [counting]);
  const now = Date.now();

  let text = "";
  let ring: number | null = null;
  if (notice?.type === "text") text = notice.text;
  if (notice?.type === "countdown") {
    const left = Math.max(0, Math.ceil((notice.until - now) / 1000));
    text = left > 0 ? `Contraseña copiada. Se borrará en ${left} s` : "Borrando del portapapeles…";
    ring = Math.max(0, Math.min(1, (notice.until - now) / (notice.total * 1000)));
  }
  const error = notice?.type === "text" && notice.error;
  return (
    <div className={`notice${error ? " notice-error" : ""}`} role="status" aria-live="polite">
      {ring !== null && (
        <svg className="ring" viewBox="0 0 36 36" aria-hidden="true">
          <circle cx="18" cy="18" r="15" className="ring-track" />
          <circle cx="18" cy="18" r="15" className="ring-fill" style={{ strokeDashoffset: 94.25 * (1 - ring) }} />
        </svg>
      )}
      {text}
    </div>
  );
}
