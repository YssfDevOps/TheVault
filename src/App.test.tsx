import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { LOGIN, mockApi, resetApi } from "./test-api";

vi.mock("./api", async (orig) => ({ ...(await orig<typeof import("./api")>()), api: mockApi }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn(), ask: vi.fn() }));
import { App } from "./App";

beforeEach(() => {
  resetApi();
  mockApi.search.mockResolvedValue([LOGIN]);
});

describe("App", () => {
  it("con la bóveda abierta va directa a la lista, sin botón de bloqueo", async () => {
    mockApi.status.mockResolvedValue({ open: true, vaultPath: "C:\\v.kdbx", problem: null });
    render(<App />);
    expect(await screen.findByRole("list", { name: "Entradas" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /bloquear/i })).not.toBeInTheDocument();
  });

  it("sin bóveda ofrece crearla", async () => {
    mockApi.status.mockResolvedValue({ open: false, vaultPath: null, problem: { code: "NoVault" } });
    render(<App />);
    expect(await screen.findByRole("button", { name: "Crear bóveda" })).toBeInTheDocument();
  });
});
