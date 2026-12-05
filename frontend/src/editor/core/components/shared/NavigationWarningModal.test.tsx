import { useEffect } from "react";
import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { MantineProvider } from "@mantine/core";
import { ToolRegistryProvider } from "@editor/contexts/ToolRegistryProvider";
import {
  NavigationProvider,
  useNavigationActions,
  useNavigationGuard,
} from "@editor/contexts/NavigationContext";
import NavigationWarningModal from "@editor/components/shared/NavigationWarningModal";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (_key: string, fallback?: string) => fallback ?? _key,
  }),
}));

interface HarnessProps {
  tool: "sign" | "pdfTextEditor" | null;
  workbench?: "viewer" | "pageEditor";
  hasApply?: boolean;
}

function Harness({
  tool,
  workbench = "viewer",
  hasApply = true,
}: HarnessProps) {
  const { actions } = useNavigationActions();
  const {
    hasUnsavedChanges,
    setHasUnsavedChanges,
    requestNavigation,
    registerNavigationWarningHandlers,
  } = useNavigationGuard();

  useEffect(() => {
    actions.setWorkbench(workbench);
    actions.setSelectedTool(tool);
    registerNavigationWarningHandlers(
      hasApply ? { onApplyAndContinue: async () => {} } : {},
    );
    setHasUnsavedChanges(true);
  }, [
    actions,
    hasApply,
    registerNavigationWarningHandlers,
    setHasUnsavedChanges,
    tool,
    workbench,
  ]);

  useEffect(() => {
    if (hasUnsavedChanges) {
      requestNavigation(() => {});
    }
  }, [hasUnsavedChanges, requestNavigation]);

  return <NavigationWarningModal />;
}

function renderModal(props: HarnessProps) {
  return render(
    <MantineProvider>
      <ToolRegistryProvider>
        <NavigationProvider>
          <Harness {...props} />
        </NavigationProvider>
      </ToolRegistryProvider>
    </MantineProvider>,
  );
}

describe("NavigationWarningModal", () => {
  it("shows sign-specific unapplied copy when switching away from the sign tool", () => {
    renderModal({ tool: "sign" });

    expect(
      screen.getByRole("heading", { name: "Signatures not applied" }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Placed signatures have not been applied/),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Apply & Switch" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Keep Adjusting" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Discard & Switch" }),
    ).toBeInTheDocument();
  });

  it("shows text-editor unapplied copy when switching away from pdfTextEditor", () => {
    renderModal({ tool: "pdfTextEditor", hasApply: false });

    expect(
      screen.getByRole("heading", { name: "Text edits not applied" }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/edits to text, images, or shapes/),
    ).toBeInTheDocument();
    expect(
      screen.queryByTestId("unsaved-save"),
    ).not.toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Return to Editing" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Discard & Switch" }),
    ).toBeInTheDocument();
  });

  it("shows page-editor unapplied copy when switching away from pageEditor", () => {
    renderModal({ tool: null, workbench: "pageEditor" });

    expect(
      screen.getByRole("heading", { name: "Page edits not applied" }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/page reorder, rotation, or deletion edits/),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Apply & Switch" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Keep Editing" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Discard & Switch" }),
    ).toBeInTheDocument();
  });

  it("shows accurate non-misleading copy in viewer/generic views", () => {
    renderModal({ tool: null, workbench: "viewer" });

    expect(
      screen.getByRole("heading", { name: "Changes not applied" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Apply & Switch" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Keep Editing" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Discard & Switch" }),
    ).toBeInTheDocument();
  });
});
