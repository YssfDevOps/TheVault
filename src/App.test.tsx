import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { LOGIN, emit, mockApi, resetApi } from "./test-api";

vi.mock("./api", async (orig) => ({ ...(await orig<typeof import("./api")>()), api: mockApi }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn(), ask: vi.fn() }));
import { App } from "./App";

beforeEach(() => {
  resetApi();
  mockApi.search.mockResolvedValue([LOGIN]);
});

describe("App", () => {
  it("bloquear desde fuera descarta un formulario a medias", async () => {
    mockApi.status.mockResolvedValue({ unlocked: true, vaultPath: "C:\\v.kdbx", vaultExists: true });
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: "Nuevo login" }));
    await userEvent.type(screen.getByLabelText("Contraseña"), "a medio escribir");
    mockApi.status.mockResolvedValue({ unlocked: false, vaultPath: "C:\\v.kdbx", vaultExists: true });
    act(() => emit("vault-locked", "inactividad"));
    expect(await screen.findByLabelText("Contraseña maestra")).toHaveValue("");
    expect(screen.queryByDisplayValue("a medio escribir")).not.toBeInTheDocument();
    expect(screen.getByText("Se bloqueó por inactividad")).toBeInTheDocument();
  });

  it("Ctrl+L bloquea", async () => {
    mockApi.status.mockResolvedValue({ unlocked: true, vaultPath: "C:\\v.kdbx", vaultExists: true });
    mockApi.lock.mockResolvedValue(undefined);
    render(<App />);
    await screen.findByRole("list", { name: "Entradas" });
    await userEvent.keyboard("{Control>}l{/Control}");
    expect(mockApi.lock).toHaveBeenCalled();
  });
});
