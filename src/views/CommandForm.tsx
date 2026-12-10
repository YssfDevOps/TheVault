import { useState, type FormEvent } from "react";
import type { CommandInput, Interpreter } from "../api";
import { FormFooter } from "./FormFooter";
import { useEntryForm } from "./useEntryForm";

const INTERPRETERS: Interpreter[] = ["PowerShell", "Cmd", "Bash"];

interface Props {
  id?: string;
  initial?: CommandInput;
  onDone: (id: string | null) => void;
  onCancel: () => void;
  /** La bóveda se recargó desde el disco: la lista debe actualizarse. */
  onReloaded?: () => void;
}

export function CommandForm({ id, initial, onDone, onCancel, onReloaded }: Props) {
  const [title, setTitle] = useState(initial?.title ?? "");
  const [command, setCommand] = useState(initial?.command ?? "");
  const [interpreter, setInterpreter] = useState<Interpreter>(initial?.interpreter ?? "PowerShell");
  const [tags, setTags] = useState((initial?.tags ?? []).join(", "));
  const [description, setDescription] = useState(initial?.description ?? "");
  const f = useEntryForm(id, onDone, onReloaded);

  function submit(e: FormEvent) {
    e.preventDefault();
    void f.save({
      kind: "command",
      title,
      command,
      interpreter,
      tags: tags.split(",").map((t) => t.trim()).filter(Boolean),
      description,
    });
  }

  return (
    <form className="entry-form" onSubmit={submit} aria-label={id ? "Editar comando" : "Nuevo comando"}>
      <h2>{id ? "Editar comando" : "Nuevo comando"}</h2>
      <label className="field">
        <span>Título</span>
        <input value={title} onChange={(e) => setTitle(e.target.value)} autoFocus={!id} placeholder="Qué hace, en pocas palabras" />
      </label>
      <label className="field">
        <span>Comando</span>
        <textarea
          className="mono terminal"
          value={command}
          onChange={(e) => setCommand(e.target.value)}
          rows={5}
          spellCheck={false}
          autoComplete="off"
        />
      </label>
      <div className="row">
        <label className="field">
          <span>Intérprete</span>
          <select value={interpreter} onChange={(e) => setInterpreter(e.target.value as Interpreter)}>
            {INTERPRETERS.map((i) => (
              <option key={i} value={i}>
                {i}
              </option>
            ))}
          </select>
        </label>
        <label className="field grow">
          <span>Etiquetas</span>
          <input value={tags} onChange={(e) => setTags(e.target.value)} placeholder="red, docker, git" />
        </label>
      </div>
      <label className="field">
        <span>Descripción</span>
        <textarea value={description} onChange={(e) => setDescription(e.target.value)} rows={2} placeholder="Cuándo lo usas" />
      </label>
      <FormFooter
        {...f}
        canDelete={!!id}
        onDelete={() => void f.remove(title || "este comando")}
        onCancel={onCancel}
        onReload={() => void f.reload()}
      />
    </form>
  );
}
