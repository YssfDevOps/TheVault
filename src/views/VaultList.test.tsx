import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { COMMAND, LOGIN, emit, mockApi, resetApi } from "../test-api";

vi.mock("../api", async (orig) => ({ ...(await orig<typeof import("../api")>()), api: mockApi }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn(), ask: vi.fn() }));
import { VaultList } from "./VaultList";

beforeEach(() => {
  resetApi();
  mockApi.search.mockResolvedValue([LOGIN, COMMAND]);
  mockApi.getEntry.mockImplementation(async (id: string) =>
    id === "l1"
      ? { kind: "login", site: "github.com", url: "https://github.com", username: "yo@correo.es", password: "zanahoria", notes: "" }
      : { kind: "command", title: "Limpiar caché DNS", command: "ipconfig /flushdns", interpreter: "PowerShell", tags: ["red"], description: "Cuando falla la red" },
  );
});

describe("VaultList", () => {
  it("muestra las entradas y filtra por tipo", async () => {
    render(<VaultList />);
    const list = await screen.findByRole("list", { name: "Entradas" });
    expect(within(list).getAllByRole("listitem")).toHaveLength(2);
    await userEvent.click(screen.getByRole("tab", { name: "Comandos" }));
    expect(within(list).getAllByRole("listitem")).toHaveLength(1);
    expect(within(list).getByText("Limpiar caché DNS")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("tab", { name: "Logins" }));
    expect(within(list).getByText("github.com")).toBeInTheDocument();
  });

  it("busca al escribir", async () => {
    render(<VaultList />);
    await screen.findByRole("list", { name: "Entradas" });
    await userEvent.type(screen.getByRole("searchbox"), "dns");
    expect(mockApi.search).toHaveBeenLastCalledWith("dns");
  });

  it("copia un comando con un clic", async () => {
    mockApi.copyCommand.mockResolvedValue(undefined);
    render(<VaultList />);
    const item = (await screen.findByText("Limpiar caché DNS")).closest("li")!;
    await userEvent.click(within(item).getByRole("button", { name: "Copiar comando" }));
    expect(mockApi.copyCommand).toHaveBeenCalledWith("c1");
    expect(await screen.findByRole("status")).toHaveTextContent("Comando copiado");
  });

  it("copiar una contraseña muestra la cuenta atrás hasta borrarla", async () => {
    mockApi.copyPassword.mockResolvedValue(20);
    render(<VaultList />);
    const item = (await screen.findByText("github.com")).closest("li")!;
    await userEvent.click(within(item).getByRole("button", { name: "Copiar contraseña" }));
    expect(mockApi.copyPassword).toHaveBeenCalledWith("l1");
    expect(await screen.findByRole("status")).toHaveTextContent("Contraseña copiada. Se borrará en 20 s");
    act(() => emit("clipboard-cleared"));
    expect(await screen.findByRole("status")).toHaveTextContent("Portapapeles borrado");
  });

  it("el detalle oculta la contraseña hasta pulsar Mostrar", async () => {
    render(<VaultList />);
    await userEvent.click(await screen.findByText("github.com"));
    const detail = await screen.findByRole("region", { name: "github.com" });
    expect(within(detail).queryByText("zanahoria")).not.toBeInTheDocument();
    await userEvent.click(within(detail).getByRole("button", { name: "Mostrar" }));
    expect(within(detail).getByText("zanahoria")).toBeInTheDocument();
  });

  it("el detalle de un comando muestra el texto completo", async () => {
    render(<VaultList />);
    await userEvent.click(await screen.findByText("Limpiar caché DNS"));
    const detail = await screen.findByRole("region", { name: "Limpiar caché DNS" });
    expect(within(detail).getByText("ipconfig /flushdns")).toBeInTheDocument();
    expect(within(detail).getByText("PowerShell")).toBeInTheDocument();
  });

  it("sin entradas invita a crear la primera", async () => {
    mockApi.search.mockResolvedValue([]);
    render(<VaultList />);
    expect(await screen.findByText("Tu bóveda está vacía")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Nuevo login" })).toBeInTheDocument();
  });
});
