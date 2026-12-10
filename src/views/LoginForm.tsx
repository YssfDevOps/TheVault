import { useState, type FormEvent } from "react";
import type { LoginInput } from "../api";
import { FormFooter } from "./FormFooter";
import { Generator } from "./Generator";
import { useEntryForm } from "./useEntryForm";

const EMPTY: LoginInput = { site: "", url: "", username: "", password: "", notes: "" };

interface Props {
  id?: string;
  initial?: LoginInput;
  onDone: (id: string | null) => void;
  onCancel: () => void;
  /** La bóveda se recargó desde el disco: la lista debe actualizarse. */
  onReloaded?: () => void;
}

export function LoginForm({ id, initial, onDone, onCancel, onReloaded }: Props) {
  const [form, setForm] = useState<LoginInput>(initial ?? EMPTY);
  const [visible, setVisible] = useState(false);
  const [generating, setGenerating] = useState(false);
  const f = useEntryForm(id, onDone, onReloaded);
  const set = (k: keyof LoginInput) => (e: { target: { value: string } }) =>
    setForm((x) => ({ ...x, [k]: e.target.value }));

  function submit(e: FormEvent) {
    e.preventDefault();
    void f.save({ kind: "login", ...form });
  }

  return (
    <form className="entry-form" onSubmit={submit} aria-label={id ? "Editar login" : "Nuevo login"}>
      <h2>{id ? "Editar login" : "Nuevo login"}</h2>
      <label className="field">
        <span>Sitio</span>
        <input value={form.site} onChange={set("site")} autoFocus={!id} placeholder="github.com" spellCheck={false} />
      </label>
      <label className="field">
        <span>URL</span>
        <input value={form.url} onChange={set("url")} placeholder="https://" spellCheck={false} />
      </label>
      <label className="field">
        <span>Usuario o email</span>
        <input value={form.username} onChange={set("username")} autoComplete="off" spellCheck={false} />
      </label>
      <div className="field">
        <label htmlFor="login-password">Contraseña</label>
        <div className="with-buttons">
          <input
            id="login-password"
            className="mono"
            type={visible ? "text" : "password"}
            value={form.password}
            onChange={set("password")}
            autoComplete="off"
            spellCheck={false}
          />
          <button type="button" onClick={() => setVisible((v) => !v)}>
            {visible ? "Ocultar" : "Mostrar"}
          </button>
          <button type="button" onClick={() => setGenerating(true)}>
            Generar
          </button>
        </div>
      </div>
      <label className="field">
        <span>Notas</span>
        <textarea value={form.notes} onChange={set("notes")} rows={3} />
      </label>
      <FormFooter
        {...f}
        canDelete={!!id}
        onDelete={() => void f.remove(form.site || "este login")}
        onCancel={onCancel}
        onReload={() => void f.reload()}
      />
      {generating && (
        <Generator
          onClose={() => setGenerating(false)}
          onUse={(password) => {
            setForm((x) => ({ ...x, password }));
            setGenerating(false);
          }}
        />
      )}
    </form>
  );
}
