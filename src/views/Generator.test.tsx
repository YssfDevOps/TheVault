import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { mockApi, resetApi } from "../test-api";

vi.mock("../api", async (orig) => ({ ...(await orig<typeof import("../api")>()), api: mockApi }));
import { Generator, forgetGeneratorOptions } from "./Generator";

beforeEach(() => {
  resetApi();
  forgetGeneratorOptions();
});

describe("Generator", () => {
  it("genera al abrir con 20 caracteres de todos los tipos", async () => {
    render(<Generator onClose={vi.fn()} />);
    expect(await screen.findByText("Gen3rada!Segura#2026")).toBeInTheDocument();
    expect(mockApi.generatePassword).toHaveBeenCalledWith({
      length: 20, upper: true, lower: true, digits: true, symbols: true, excludeSimilar: false,
    });
    expect(screen.getByText(/Muy fuerte/)).toBeInTheDocument();
  });

  it("cambiar la longitud vuelve a generar", async () => {
    render(<Generator onClose={vi.fn()} />);
    await screen.findByText("Gen3rada!Segura#2026");
    fireEvent.change(screen.getByLabelText("Longitud"), { target: { value: "32" } });
    expect(mockApi.generatePassword).toHaveBeenLastCalledWith(expect.objectContaining({ length: 32 }));
  });

  it("las opciones se pueden combinar", async () => {
    render(<Generator onClose={vi.fn()} />);
    await screen.findByText("Gen3rada!Segura#2026");
    await userEvent.click(screen.getByLabelText("Símbolos"));
    await userEvent.click(screen.getByLabelText("Excluir caracteres parecidos (I l 1 O 0 o)"));
    expect(mockApi.generatePassword).toHaveBeenLastCalledWith(
      expect.objectContaining({ symbols: false, excludeSimilar: true }),
    );
  });

  it("no deja desmarcar todos los tipos", async () => {
    render(<Generator onClose={vi.fn()} />);
    await screen.findByText("Gen3rada!Segura#2026");
    for (const name of ["Mayúsculas", "Minúsculas", "Números"]) await userEvent.click(screen.getByLabelText(name));
    expect(screen.getByLabelText("Símbolos")).toBeDisabled();
  });

  it("copiar usa el portapapeles privado", async () => {
    mockApi.copyGenerated.mockResolvedValue(20);
    render(<Generator onClose={vi.fn()} />);
    await screen.findByText("Gen3rada!Segura#2026");
    await userEvent.click(screen.getByRole("button", { name: "Copiar" }));
    expect(mockApi.copyGenerated).toHaveBeenCalledWith("Gen3rada!Segura#2026");
  });

  it("con onUse ofrece Usar esta", async () => {
    const onUse = vi.fn();
    render(<Generator onClose={vi.fn()} onUse={onUse} />);
    await screen.findByText("Gen3rada!Segura#2026");
    await userEvent.click(screen.getByRole("button", { name: "Usar esta" }));
    expect(onUse).toHaveBeenCalledWith("Gen3rada!Segura#2026");
  });
});
