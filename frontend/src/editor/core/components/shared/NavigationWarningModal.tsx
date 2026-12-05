import { useRef, useEffect, useState } from "react";
import { flushSync } from "react-dom";
import { useTranslation } from "react-i18next";
import {
  useNavigationGuard,
  useNavigationState,
} from "@editor/contexts/NavigationContext";
import { UnsavedChangesDialog } from "@editor/components/shared/UnsavedChangesDialog";

const NavigationWarningModal = () => {
  const { t } = useTranslation();
  const { selectedTool, workbench } = useNavigationState();
  const {
    showNavigationWarning,
    hasUnsavedChanges,
    pendingNavigation,
    cancelNavigation,
    setHasUnsavedChanges,
    navigationWarningHandlersRef,
  } = useNavigationGuard();

  const [saving, setSaving] = useState(false);
  const savingRef = useRef(false);

  // Store pendingNavigation in a ref so async handlers always have the latest,
  // not a stale closure captured before an await.
  const pendingNavigationRef = useRef(pendingNavigation);
  useEffect(() => {
    pendingNavigationRef.current = pendingNavigation;
  }, [pendingNavigation]);

  const handleKeepWorking = () => {
    if (savingRef.current) return;
    cancelNavigation();
  };

  const finishAndNavigate = () => {
    const nav = pendingNavigationRef.current;
    // Compound navigation can invoke more guards; they must see the resolved edits.
    flushSync(() => {
      setHasUnsavedChanges(false);
      cancelNavigation();
    });
    if (nav) {
      nav();
    }
  };

  const handleDiscardChanges = async () => {
    if (savingRef.current) return;
    const handlers = navigationWarningHandlersRef.current;
    if (handlers?.onDiscardAndContinue) {
      await handlers.onDiscardAndContinue();
    }
    finishAndNavigate();
  };

  const handleApplyAndContinue = async () => {
    if (savingRef.current) return;
    savingRef.current = true;
    setSaving(true);
    const handlers = navigationWarningHandlersRef.current;
    try {
      if (handlers?.onApplyAndContinue) {
        await handlers.onApplyAndContinue();
      }
      finishAndNavigate();
    } catch (error) {
      console.error("Failed to apply changes before navigating:", error);
    } finally {
      savingRef.current = false;
      setSaving(false);
    }
  };

  const handleExportAndContinue = async () => {
    const handlers = navigationWarningHandlersRef.current;
    if (handlers?.onExportAndContinue) {
      await handlers.onExportAndContinue();
    }
    finishAndNavigate();
  };

  // Read handler availability at render time for button visibility
  const handlers = navigationWarningHandlersRef.current;
  const hasApply = !!handlers?.onApplyAndContinue;
  const hasExport = !!handlers?.onExportAndContinue;

  // Only show modal if there are unsaved changes AND there's an actual pending navigation
  if (!hasUnsavedChanges || !pendingNavigation) {
    return null;
  }

  let copy: {
    title?: string;
    body?: string;
    saveLabel?: string;
    keepWorkingLabel?: string;
    discardLabel?: string;
  } = {};

  if (selectedTool === "sign") {
    copy = {
      title: t("sign.unsavedSwitch.title", "Signatures not applied"),
      body: t(
        "sign.unsavedSwitch.body",
        "Placed signatures have not been applied to this document yet. Applying locks them onto the page; click Save afterwards to write the file to disk.",
      ),
      saveLabel: t("sign.unsavedSwitch.applyAndSwitch", "Apply & Switch"),
      keepWorkingLabel: t("sign.unsavedSwitch.keepEditing", "Keep Adjusting"),
      discardLabel: t(
        "sign.unsavedSwitch.discardAndSwitch",
        "Discard & Switch",
      ),
    };
  } else if (selectedTool === "pdfTextEditor") {
    copy = {
      title: t("pdfTextEditor.unsavedSwitch.title", "Text edits not applied"),
      body: t(
        "pdfTextEditor.unsavedSwitch.body",
        "Your edits to text, images, or shapes have not been written to the document yet. Switching now will discard them; return and click Save PDF or Save first to keep them.",
      ),
      keepWorkingLabel: t(
        "pdfTextEditor.unsavedSwitch.keepEditing",
        "Return to Editing",
      ),
      discardLabel: t(
        "pdfTextEditor.unsavedSwitch.discardAndSwitch",
        "Discard & Switch",
      ),
    };
  } else if (workbench === "pageEditor") {
    copy = {
      title: t("pageTracks.unsavedSwitch.title", "Page edits not applied"),
      body: t(
        "pageTracks.unsavedSwitch.body",
        "Your page reorder, rotation, or deletion edits have not been applied to the document yet. Applying keeps them in the document; click Save afterwards to write the file to disk.",
      ),
      saveLabel: t("pageTracks.unsavedSwitch.applyAndSwitch", "Apply & Switch"),
      discardLabel: t(
        "pageTracks.unsavedSwitch.discardAndSwitch",
        "Discard & Switch",
      ),
    };
  }

  return (
    <UnsavedChangesDialog
      opened={showNavigationWarning}
      saving={saving}
      onKeepWorking={handleKeepWorking}
      onDiscard={handleDiscardChanges}
      onSave={hasApply ? handleApplyAndContinue : undefined}
      onExport={hasExport ? handleExportAndContinue : undefined}
      {...copy}
    />
  );
};

export default NavigationWarningModal;
