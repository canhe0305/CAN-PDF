import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useCansModeWorkflow } from "@editor/components/cans/useCansModeWorkflow";
import { registerUnsavedWorkChecker } from "@editor/services/unsavedWork";

describe("useCansModeWorkflow", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("auto-commits dirty edits in memory when switching modes without opening the navigation warning", async () => {
    let dirty = true;
    const unregister = registerUnsavedWorkChecker(() => dirty);
    const onApplyAndContinue = vi.fn(async () => {
      dirty = false;
    });
    const setHasUnsavedChanges = vi.fn();
    const requestNavigation = vi.fn();
    const navigate = vi.fn();

    const { result } = renderHook(() =>
      useCansModeWorkflow({
        hasFiles: true,
        saving: false,
        hasUnsavedChanges: true,
        setHasUnsavedChanges,
        navigationWarningHandlersRef: { current: { onApplyAndContinue } },
        requestNavigation,
      }),
    );

    await act(async () => {
      await result.current.switchMode(navigate);
    });

    expect(onApplyAndContinue).toHaveBeenCalledOnce();
    expect(setHasUnsavedChanges).toHaveBeenCalledWith(false);
    expect(requestNavigation).not.toHaveBeenCalled();
    expect(navigate).toHaveBeenCalledOnce();
    expect(result.current.hasDiskDirty).toBe(true);
    unregister();
  });

  it("switches immediately when clean without invoking onApplyAndContinue", async () => {
    const onApplyAndContinue = vi.fn();
    const requestNavigation = vi.fn();
    const navigate = vi.fn();

    const { result } = renderHook(() =>
      useCansModeWorkflow({
        hasFiles: true,
        saving: false,
        hasUnsavedChanges: false,
        navigationWarningHandlersRef: { current: { onApplyAndContinue } },
        requestNavigation,
      }),
    );

    await act(async () => {
      await result.current.switchMode(navigate);
    });

    expect(onApplyAndContinue).not.toHaveBeenCalled();
    expect(requestNavigation).not.toHaveBeenCalled();
    expect(navigate).toHaveBeenCalledOnce();
    expect(result.current.hasDiskDirty).toBe(false);
  });

  it("prompts on close after auto-committed edits until markSavedToDisk is called", async () => {
    const unregister = registerUnsavedWorkChecker(() => true);
    const onApplyAndContinue = vi.fn(async () => {});
    const setHasUnsavedChanges = vi.fn();
    const requestNavigation = vi.fn((fn: () => void) => fn());
    const closeAction = vi.fn();

    const { result, rerender } = renderHook(
      ({ hasUnsavedChanges }) =>
        useCansModeWorkflow({
          hasFiles: true,
          saving: false,
          hasUnsavedChanges,
          setHasUnsavedChanges,
          navigationWarningHandlersRef: { current: { onApplyAndContinue } },
          requestNavigation,
        }),
      { initialProps: { hasUnsavedChanges: true } },
    );

    await act(async () => {
      await result.current.switchMode(() => {});
    });
    unregister();
    rerender({ hasUnsavedChanges: false });

    act(() => {
      result.current.requestClose(closeAction);
    });

    expect(closeAction).not.toHaveBeenCalled();
    expect(result.current.pendingCloseAction).not.toBeNull();

    act(() => {
      result.current.clearPendingClose();
      result.current.markSavedToDisk();
    });

    act(() => {
      result.current.requestClose(closeAction);
    });

    expect(result.current.pendingCloseAction).toBeNull();
    expect(closeAction).toHaveBeenCalledOnce();
  });
});
