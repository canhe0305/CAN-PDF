import { renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { useWorkbenchPin } from "@editor/tools/pdfTextEditor/hooks/useWorkbenchPin";

const mocks = vi.hoisted(() => ({
  register: vi.fn(),
  unregister: vi.fn(),
  setData: vi.fn(),
  clearData: vi.fn(),
  setLeftPanelView: vi.fn(),
  setWorkbench: vi.fn(),
  unregisterIdentity: 0,
}));

vi.mock("@editor/contexts/ToolWorkflowContext", () => ({
  useToolWorkflow: () => ({
    registerCustomWorkbenchView: mocks.register,
    // A fresh function each render, as the real provider produces whenever
    // navigation state (such as the dirty flag) changes.
    unregisterCustomWorkbenchView: (id: string) => mocks.unregister(id),
    setCustomWorkbenchViewData: mocks.setData,
    clearCustomWorkbenchViewData: mocks.clearData,
    setLeftPanelView: mocks.setLeftPanelView,
  }),
}));
vi.mock("@editor/contexts/NavigationContext", () => ({
  useNavigationActions: () => ({
    actions: { setWorkbench: mocks.setWorkbench },
  }),
  useNavigationState: () => ({
    selectedTool: "pdfTextEditor",
    workbench: "custom:pdfTextEditor",
  }),
}));

describe("useWorkbenchPin", () => {
  it("keeps the editor view registered across re-renders and unregisters only on unmount", () => {
    const options = {
      workbenchId: "custom:pdfTextEditor" as const,
      workbenchViewId: "pdfTextEditorWorkbench",
      label: "Editor",
      icon: null,
      component: () => null,
      takeOverScreen: false,
    };
    const { rerender, unmount } = renderHook(() => useWorkbenchPin(options));

    rerender();
    rerender();

    expect(mocks.register).toHaveBeenCalledTimes(1);
    expect(mocks.unregister).not.toHaveBeenCalled();

    unmount();

    expect(mocks.unregister).toHaveBeenCalledWith("pdfTextEditorWorkbench");
  });
});
