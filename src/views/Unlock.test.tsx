import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { mockApi, resetApi } from "../test-api";

vi.mock("../api", async (orig) => ({ ...(await orig<typeof import("../api")>()), api: mockApi }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
import { Unlock } from "./Unlock";

beforeEach(resetApi);

describe("Unlock", () => {
  it("abre la bóveda recordada con la contraseña", async () => {
    mockApi.unlock.mockResolvedValue(undefined);
    const onUnlocked = vi.fn();
    render(<Unlock status={{ unlocked: false, vaultPath: "C:\\b\\v.kdbx", vaultExists: true }} onUnlocked={onUnlocked} />);
    expect(screen.getByText("v.kdbx")).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Contraseña maestra"), "mi clave maestra{Enter}");
    expect(mockApi.unlock).toHaveBeenCalledWith("C:\\b\\v.kdbx", "mi clave maestra", null);
    expect(onUnlocked).toHaveBeenCalled();
  });

  it("con una contraseña errónea avisa y vacía el campo", async () => {
    mockApi.unlock.mockRejectedValue({ code: "BadCredentials" });
    render(<Unlock status={{ unlocked: false, vaultPath: "C:\\v.kdbx", vaultExists: true }} onUnlocked={vi.fn()} />);
    const field = screen.getByLabelText("Contraseña maestra");
    await userEvent.type(field, "equivocada{Enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent("Contraseña o archivo clave incorrectos");
    expect(field).toHaveValue("");
    expect(field).toHaveFocus();
  });

  it("sin bóveda, ofrece crear una", () => {
    render(<Unlock status={{ unlocked: false, vaultPath: null, vaultExists: false }} onUnlocked={vi.fn()} />);
    expect(screen.getByRole("heading", { name: "Crear una bóveda" })).toBeInTheDocument();
  });

  it("crear exige repetir la contraseña", async () => {
    const dialog = await import("@tauri-apps/plugin-dialog");
    vi.mocked(dialog.save).mockResolvedValue("C:\\nueva.kdbx");
    mockApi.createVault.mockResolvedValue(undefined);
    const onUnlocked = vi.fn();
    render(<Unlock status={{ unlocked: false, vaultPath: null, vaultExists: false }} onUnlocked={onUnlocked} />);
    await userEvent.click(screen.getByRole("button", { name: "Elegir dónde guardarla" }));
    expect(await screen.findByText("nueva.kdbx")).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Contraseña maestra"), "una clave muy larga");
    await userEvent.type(screen.getByLabelText("Repite la contraseña"), "una clave distinta");
    await userEvent.click(screen.getByRole("button", { name: "Crear bóveda" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Las contraseñas no coinciden");
    expect(mockApi.createVault).not.toHaveBeenCalled();

    await userEvent.clear(screen.getByLabelText("Repite la contraseña"));
    await userEvent.type(screen.getByLabelText("Repite la contraseña"), "una clave muy larga");
    await userEvent.click(screen.getByRole("button", { name: "Crear bóveda" }));
    expect(mockApi.createVault).toHaveBeenCalledWith("C:\\nueva.kdbx", "una clave muy larga", null);
    expect(onUnlocked).toHaveBeenCalled();
  });

  it("crear avisa de contraseñas cortas antes de llamar a Rust", async () => {
    const dialog = await import("@tauri-apps/plugin-dialog");
    vi.mocked(dialog.save).mockResolvedValue("C:\\n.kdbx");
    render(<Unlock status={{ unlocked: false, vaultPath: null, vaultExists: false }} onUnlocked={vi.fn()} />);
    await userEvent.click(screen.getByRole("button", { name: "Elegir dónde guardarla" }));
    await screen.findByText("n.kdbx");
    await userEvent.type(screen.getByLabelText("Contraseña maestra"), "corta");
    await userEvent.type(screen.getByLabelText("Repite la contraseña"), "corta");
    await userEvent.click(screen.getByRole("button", { name: "Crear bóveda" }));
    expect(screen.getByRole("alert")).toHaveTextContent("al menos 12 caracteres");
    expect(mockApi.createVault).not.toHaveBeenCalled();
  });
});
