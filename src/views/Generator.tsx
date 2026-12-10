import { useEffect, useRef, useState } from "react";
import { api, DEFAULT_GENERATOR, errorText, strength, type Generated, type GeneratorOptions } from "../api";

type ClassKey = "upper" | "lower" | "digits" | "symbols";

const CLASSES: { key: ClassKey; label: string; sample: string }[] = [
  { key: "upper", label: "Mayúsculas", sample: "A–Z" },
  { key: "lower", label: "Minúsculas", sample: "a–z" },
  { key: "digits", label: "Números", sample: "0–9" },
  { key: "symbols", label: "Símbolos", sample: "!@#$%…" },
];

// Las opciones se recuerdan mientras la app está abierta.
let remembered: GeneratorOptions = DEFAULT_GENERATOR;
export const forgetGeneratorOptions = () => {
  remembered = DEFAULT_GENERATOR;
};

interface Props {
  onClose: () => void;
  /** Si se pasa, aparece «Usar esta» para rellenar un formulario. */
  onUse?: (password: string) => void;
}

export function Generator({ onClose, onUse }: Props) {
  const [options, setOptions] = useState<GeneratorOptions>(remembered);
  const [result, setResult] = useState<Generated | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const request = useRef(0);

  async function generate(opts: GeneratorOptions) {
    const n = ++request.current;
    try {
      const generated = await api.generatePassword(opts);
      if (n === request.current) {
        setResult(generated);
        setError(null);
        setMessage(null);
      }
    } catch (err) {
      if (n === request.current) setError(errorText(err));
    }
  }

  useEffect(() => {
    remembered = options;
    void generate(options);
  }, [options]);

  const checked = CLASSES.filter((c) => options[c.key]).length;
  const set = (patch: Partial<GeneratorOptions>) => setOptions((o) => ({ ...o, ...patch }));

  async function copy() {
    if (!result) return;
    try {
      const seconds = await api.copyGenerated(result.password);
      setMessage(`Copiada. Se borrará del portapapeles en ${seconds} s`);
    } catch (err) {
      setError(errorText(err));
    }
  }

  const s = result ? strength(result.entropyBits) : null;

  return (
    <div className="overlay" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <section
        className="dialog generator"
        role="dialog"
        aria-modal="true"
        aria-labelledby="gen-title"
        onKeyDown={(e) => e.key === "Escape" && onClose()}
      >
        <h2 id="gen-title">Generador de contraseñas</h2>

        <output className="gen-result" aria-live="polite">
          {result ? <code>{result.password}</code> : <span className="muted">Generando…</span>}
        </output>
        {s && result && (
          <div className={`meter level-${s.level}`}>
            <span className="meter-bar" aria-hidden="true">
              <i />
              <i />
              <i />
              <i />
            </span>
            <span>
              {s.label} ({Math.round(result.entropyBits)} bits)
            </span>
          </div>
        )}

        <div className="gen-length">
          <label htmlFor="gen-length">Longitud</label>
          <input
            id="gen-length"
            type="range"
            min={8}
            max={128}
            value={options.length}
            onChange={(e) => set({ length: Number(e.target.value) })}
          />
          <output htmlFor="gen-length">{options.length}</output>
        </div>

        <fieldset className="gen-classes">
          <legend>Incluir</legend>
          {CLASSES.map((c) => (
            <div key={c.key} className="check">
              <input
                id={`gen-${c.key}`}
                type="checkbox"
                checked={options[c.key]}
                disabled={options[c.key] && checked === 1}
                onChange={(e) => set({ [c.key]: e.target.checked })}
              />
              <label htmlFor={`gen-${c.key}`}>{c.label}</label>
              <small aria-hidden="true">{c.sample}</small>
            </div>
          ))}
          <label className="check wide">
            <input
              type="checkbox"
              checked={options.excludeSimilar}
              onChange={(e) => set({ excludeSimilar: e.target.checked })}
            />
            <span>Excluir caracteres parecidos (I l 1 O 0 o)</span>
          </label>
        </fieldset>

        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {message && <p className="ok">{message}</p>}

        <div className="actions">
          <button type="button" onClick={() => void generate(options)}>
            Otra
          </button>
          <button type="button" onClick={copy} disabled={!result}>
            Copiar
          </button>
          {onUse && (
            <button type="button" className="primary" disabled={!result} onClick={() => result && onUse(result.password)}>
              Usar esta
            </button>
          )}
          <button type="button" className="ghost" onClick={onClose}>
            Cerrar
          </button>
        </div>
      </section>
    </div>
  );
}
