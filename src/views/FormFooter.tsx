interface Props {
  error: string | null;
  conflict: boolean;
  info: string | null;
  busy: boolean;
  canDelete: boolean;
  onDelete: () => void;
  onCancel: () => void;
  onReload: () => void;
}

export function FormFooter({ error, conflict, info, busy, canDelete, onDelete, onCancel, onReload }: Props) {
  return (
    <>
      {error && (
        <div className="error" role="alert">
          <p>{error}</p>
          {conflict && (
            <>
              <p>Otro programa, por ejemplo KeePassXC, la ha guardado mientras estaba abierta.</p>
              <button type="button" onClick={onReload}>
                Recargar la bóveda
              </button>
            </>
          )}
        </div>
      )}
      {info && <p className="ok">{info}</p>}
      <div className="actions">
        <button type="submit" className="primary" disabled={busy}>
          Guardar
        </button>
        <button type="button" className="ghost" onClick={onCancel}>
          Cancelar
        </button>
        {canDelete && (
          <button type="button" className="danger" onClick={onDelete} disabled={busy}>
            Borrar
          </button>
        )}
      </div>
    </>
  );
}
