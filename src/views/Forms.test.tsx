import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { mockApi, resetApi } from "../test-api";

vi.mock("../api", async (orig) => ({ ...(await orig<typeof import("../api")>()), api: mockApi }));
const ask = vi.fn();
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn(), ask: (...a: unknown[]) => ask(...a) }));
import { CommandForm } from "./CommandForm";
import { LoginForm } from "./LoginForm";

beforeEach(() => {
  resetApi();
  ask.mockReset();
});

const existing = { site: "github.com", url: "", username: "yo", password: "vieja", notes: "" };

describe("LoginForm", () => {
  it("la contraseña empieza oculta y se puede mostrar", async () => {
    render(<LoginForm id="l1" initial={existing} onDone={vi.fn()} onCancel={vi.fn()} />);
    const pass = screen.getByLabelText("Contraseña");
    expect(pass).toHaveAttribute("type", "password");
    await userEvent.click(screen.getByRole("button", { name: "Mostrar" }));
    expect(pass).toHaveAttribute("type", "text");
  });

  it("Generar rellena la contraseña con la del generador", async () => {
    render(<LoginForm onDone={vi.fn()} onCancel={vi.fn()} />);
    await userEvent.click(screen.getByRole("button", { name: "Generar" }));
    await userEvent.click(await screen.findByRole("button", { name: "Usar esta" }));
    expect(screen.getByLabelText("Contraseña")).toHaveValue("Gen3rada!Segura#2026");
  });

  it("guarda un login nuevo", async () => {
    mockApi.addEntry.mockResolvedValue("nuevo");
    const onDone = vi.fn();
    render(<LoginForm onDone={onDone} onCancel={vi.fn()} />);
    await userEvent.type(screen.getByLabelText("Sitio"), "banco.es");
    await userEvent.type(screen.getByLabelText("Usuario o email"), "titular");
    await userEvent.type(screen.getByLabelText("Contraseña"), "p@ss");
    await userEvent.click(screen.getByRole("button", { name: "Guardar" }));
    expect(mockApi.addEntry).toHaveBeenCalledWith({
      kind: "login", site: "banco.es", url: "", username: "titular", password: "p@ss", notes: "",
    });
    expect(onDone).toHaveBeenCalledWith("nuevo");
  });

  it("borrar pide confirmación", async () => {
    mockApi.deleteEntry.mockResolvedValue(undefined);
    const onDone = vi.fn();
    render(<LoginForm id="l1" initial={existing} onDone={onDone} onCancel={vi.fn()} />);
    ask.mockResolvedValueOnce(false);
    await userEvent.click(screen.getByRole("button", { name: "Borrar" }));
    expect(ask).toHaveBeenCalled();
    expect(mockApi.deleteEntry).not.toHaveBeenCalled();
    ask.mockResolvedValueOnce(true);
    await userEvent.click(screen.getByRole("button", { name: "Borrar" }));
    expect(mockApi.deleteEntry).toHaveBeenCalledWith("l1");
    expect(onDone).toHaveBeenCalledWith(null);
  });

  it("un conflicto explica qué pasó, recarga y conserva lo escrito", async () => {
    mockApi.updateEntry.mockRejectedValueOnce({ code: "Conflict" }).mockResolvedValueOnce(undefined);
    mockApi.reloadVault.mockResolvedValue(undefined);
    const onDone = vi.fn();
    const onReloaded = vi.fn();
    render(<LoginForm id="l1" initial={existing} onDone={onDone} onCancel={vi.fn()} onReloaded={onReloaded} />);
    await userEvent.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("La bóveda ha cambiado en el disco");
    await userEvent.click(screen.getByRole("button", { name: "Recargar la bóveda" }));
    expect(mockApi.reloadVault).toHaveBeenCalled();
    expect(onReloaded).toHaveBeenCalled();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByText("Bóveda recargada. Guarda de nuevo para aplicar tus cambios.")).toBeInTheDocument();
    expect(screen.getByLabelText("Sitio")).toHaveValue("github.com");
    await userEvent.click(screen.getByRole("button", { name: "Guardar" }));
    expect(onDone).toHaveBeenCalledWith("l1");
  });
});

describe("CommandForm", () => {
  it("guarda un comando con intérprete y etiquetas", async () => {
    mockApi.addEntry.mockResolvedValue("c9");
    render(<CommandForm onDone={vi.fn()} onCancel={vi.fn()} />);
    await userEvent.type(screen.getByLabelText("Título"), "Ver puertos");
    await userEvent.type(screen.getByLabelText("Comando"), "netstat -ano");
    await userEvent.selectOptions(screen.getByLabelText("Intérprete"), "Cmd");
    await userEvent.type(screen.getByLabelText("Etiquetas"), "red, windows");
    await userEvent.click(screen.getByRole("button", { name: "Guardar" }));
    expect(mockApi.addEntry).toHaveBeenCalledWith({
      kind: "command", title: "Ver puertos", command: "netstat -ano", interpreter: "Cmd",
      tags: ["red", "windows"], description: "",
    });
  });

  it("muestra el error de validación de Rust", async () => {
    mockApi.addEntry.mockRejectedValue({ code: "Invalid", message: "Falta el comando" });
    render(<CommandForm onDone={vi.fn()} onCancel={vi.fn()} />);
    await userEvent.type(screen.getByLabelText("Título"), "x");
    await userEvent.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Falta el comando");
  });
});
