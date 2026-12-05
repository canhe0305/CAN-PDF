import { useCallback, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { NavigationWarningHandlers } from "@editor/contexts/NavigationContext";
import { hasUnsavedWork } from "@editor/services/unsavedWork";

function isEditableElement(el: Element | null): el is HTMLElement {
  if (!(el instanceof HTMLElement)) return false;
  return (
    el.isContentEditable || el.tagName === "INPUT" || el.tagName === "TEXTAREA"
  );
}

async function flushFocusedEdit(): Promise<void> {
  const active = document.activeElement;
  if (!(active instanceof HTMLElement)) return;
  const editable = isEditableElement(active);
  active.blur?.();
  if (editable) {
    // Allow TextRunOverlay blur commit and useUnsavedChangesGuard effect to flush.
    await new Promise<void>((resolve) => window.setTimeout(resolve, 0));
  }
}

export interface CommitResult {
  ok: boolean;
  committed: boolean;
}

export interface UseCansModeWorkflowOptions {
  hasFiles: boolean;
  saving: boolean;
  hasUnsavedChanges?: boolean;
  setHasUnsavedChanges?: (hasChanges: boolean) => void;
  navigationWarningHandlersRef?: React.RefObject<NavigationWarningHandlers | null>;
  requestNavigation: (navigationFn: () => void) => void;
  onError?: (message: string) => void;
}

export function useCansModeWorkflow({
  hasFiles,
  saving,
  hasUnsavedChanges = false,
  setHasUnsavedChanges,
  navigationWarningHandlersRef,
  requestNavigation,
  onError,
}: UseCansModeWorkflowOptions) {
  const [hasDiskDirty, setHasDiskDirty] = useState(false);
  const [switchingMode, setSwitchingMode] = useState(false);
  const [pendingCloseAction, setPendingCloseAction] = useState<
    (() => void) | null
  >(null);

  const hasUnsavedChangesRef = useRef(hasUnsavedChanges);
  hasUnsavedChangesRef.current = hasUnsavedChanges;

  const hasDiskDirtyRef = useRef(false);
  const switchingModeRef = useRef(false);

  useEffect(() => {
    if (!hasFiles) {
      hasDiskDirtyRef.current = false;
      setHasDiskDirty(false);
      setPendingCloseAction(null);
    }
  }, [hasFiles]);

  const markSavedToDisk = useCallback(() => {
    hasDiskDirtyRef.current = false;
    setHasDiskDirty(false);
  }, []);

  const commitCurrentModeToMemory =
    useCallback(async (): Promise<CommitResult> => {
      await flushFocusedEdit();
      const hasPending = hasUnsavedChangesRef.current || hasUnsavedWork();
      if (!hasPending) {
        return { ok: true, committed: false };
      }

      const applyHandler =
        navigationWarningHandlersRef?.current?.onApplyAndContinue;
      if (!applyHandler) {
        return { ok: false, committed: false };
      }

      await applyHandler();
      hasDiskDirtyRef.current = true;
      setHasDiskDirty(true);
      if (setHasUnsavedChanges) {
        flushSync(() => {
          setHasUnsavedChanges(false);
        });
      }
      // Allow FileContext stateRef.current to update after consumeFiles.
      await new Promise<void>((resolve) => window.setTimeout(resolve, 0));
      return { ok: true, committed: true };
    }, [navigationWarningHandlersRef, setHasUnsavedChanges]);

  const switchMode = useCallback(
    async (navigate: () => void) => {
      if (switchingModeRef.current || saving) return;
      switchingModeRef.current = true;
      setSwitchingMode(true);
      onError?.("");
      try {
        const result = await commitCurrentModeToMemory();
        if (result.ok) {
          navigate();
        } else {
          requestNavigation(navigate);
        }
      } catch (error) {
        onError?.(error instanceof Error ? error.message : String(error));
      } finally {
        switchingModeRef.current = false;
        setSwitchingMode(false);
      }
    },
    [commitCurrentModeToMemory, onError, requestNavigation, saving],
  );

  const openCloseConfirmIfDirty = useCallback(
    (action: () => void) => {
      const needsSave =
        hasDiskDirtyRef.current ||
        hasUnsavedChangesRef.current ||
        hasUnsavedWork();
      if (!needsSave) {
        requestNavigation(action);
        return;
      }
      setPendingCloseAction(() => action);
    },
    [requestNavigation],
  );

  const requestClose = useCallback(
    (action: () => void) => {
      const active = document.activeElement;
      if (isEditableElement(active)) {
        active.blur?.();
        window.setTimeout(() => openCloseConfirmIfDirty(action), 0);
        return;
      }
      openCloseConfirmIfDirty(action);
    },
    [openCloseConfirmIfDirty],
  );

  const clearPendingClose = useCallback(() => {
    setPendingCloseAction(null);
  }, []);

  const finishCloseWithoutSave = useCallback(() => {
    const action = pendingCloseAction;
    setPendingCloseAction(null);
    hasDiskDirtyRef.current = false;
    setHasDiskDirty(false);
    if (setHasUnsavedChanges) {
      flushSync(() => {
        setHasUnsavedChanges(false);
      });
    }
    action?.();
  }, [pendingCloseAction, setHasUnsavedChanges]);

  return {
    hasDiskDirty,
    switchingMode,
    pendingCloseAction,
    commitCurrentModeToMemory,
    switchMode,
    requestClose,
    clearPendingClose,
    finishCloseWithoutSave,
    markSavedToDisk,
  };
}
