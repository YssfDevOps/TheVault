import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { mockApi, resetApi } from "../test-api";

vi.mock("../api", async (orig) => ({ ...(await orig<typeof import("../api")>()), api: mockApi }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
import { Welcome } from "./Welcome";

beforeEach(() => {
  resetApi();
  vi.mocked(open).mockReset();
  vi.mocked(save).mockReset();
});

const NONE = { open: false, vaultPath: null, problem: { code: "NoVault" as const } };

describe("Welcome", () => {
  it("crea la bóveda donde elijas, sin pedir contraseña", async () => {
    vi.mocked(save).mockResolvedValue("C:\\Docs\\boveda.kdbx");
    mockApi.createVault.mockResolvedValue(undefined);
    const onOpened = vi.fn();
    render(<Welcome startup={NONE} onOpened={onOpened} />);
    expect(screen.queryByText(/contraseña/i)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Crear bóveda" }));
    expect(mockApi.createVault).toHaveBeenCalledWith("C:\\Docs\\boveda.kdbx");
    expect(onOpened).toHaveBeenCalled();
  });

  it("si cancelas el diálogo no crea nada", async () => {
    vi.mocked(save).mockResolvedValue(null);
    render(<Welcome startup={NONE} onOpened={vi.fn()} />);
    await userEvent.click(screen.getByRole("button", { name: "Crear bóveda" }));
    expect(mockApi.createVault).not.toHaveBeenCalled();
  });

  it("abre una bóveda con la clave que ya guarda este PC", async () => {
    vi.mocked(open).mockResolvedValueOnce("D:\\v.kdbx");
    mockApi.importVault.mockResolvedValue(undefined);
    const onOpened = vi.fn();
    render(<Welcome startup={NONE} onOpened={onOpened} />);
    await userEvent.click(screen.getByRole("button", { name: "Abrir una bóveda" }));
    expect(mockApi.importVault).toHaveBeenCalledWith("D:\\v.kdbx", null);
    expect(open).toHaveBeenCalledTimes(1);
    expect(onOpened).toHaveBeenCalled();
  });

  it("si este PC no tiene su clave, pide el archivo clave", async () => {
    vi.mocked(open).mockResolvedValueOnce("E:\\copia.kdbx").mockResolvedValueOnce("E:\\copia.keyx");
    mockApi.importVault.mockRejectedValueOnce({ code: "MissingKey" }).mockResolvedValueOnce(undefined);
    const onOpened = vi.fn();
    render(<Welcome startup={NONE} onOpened={onOpened} />);
    await userEvent.click(screen.getByRole("button", { name: "Abrir una bóveda" }));
    expect(mockApi.importVault).toHaveBeenLastCalledWith("E:\\copia.kdbx", "E:\\copia.keyx");
    expect(onOpened).toHaveBeenCalled();
  });

  it("si falta la clave, la pide para la bóveda recordada", async () => {
    vi.mocked(open).mockResolvedValueOnce("E:\\v.keyx");
    mockApi.importVault.mockResolvedValue(undefined);
    render(
      <Welcome startup={{ open: false, vaultPath: "C:\\b\\v.kdbx", problem: { code: "MissingKey" } }} onOpened={vi.fn()} />,
    );
    expect(screen.getByText(/v\.kdbx/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Elegir archivo clave" }));
    expect(mockApi.importVault).toHaveBeenCalledWith("C:\\b\\v.kdbx", "E:\\v.keyx");
  });

  it("un archivo clave equivocado se explica", async () => {
    vi.mocked(open).mockResolvedValueOnce("E:\\copia.kdbx").mockResolvedValueOnce("E:\\otra.keyx");
    mockApi.importVault.mockRejectedValueOnce({ code: "MissingKey" }).mockRejectedValue({ code: "BadCredentials" });
    const onOpened = vi.fn();
    render(<Welcome startup={NONE} onOpened={onOpened} />);
    await userEvent.click(screen.getByRole("button", { name: "Abrir una bóveda" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Ese archivo clave no abre esta bóveda");
    expect(onOpened).not.toHaveBeenCalled();
  });

  it("muestra otros problemas al abrir", () => {
    render(<Welcome startup={{ open: false, vaultPath: "C:\\v.kdbx", problem: { code: "Corrupt" } }} onOpened={vi.fn()} />);
    expect(screen.getByRole("alert")).toHaveTextContent("El archivo está dañado o no es una bóveda");
  });
});
