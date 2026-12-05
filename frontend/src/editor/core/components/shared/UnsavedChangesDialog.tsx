/**
 * The one "unsaved changes" dialog. Navigation and the form editor's tab switch both render it,
 * so the choice looks identical wherever it interrupts you; only the actions behind it differ.
 */
import { Modal, Text, Group, Stack, rem } from "@mantine/core";
import { useTranslation } from "react-i18next";
import { Icon } from "@editor/ui/Icon";
import { Button } from "@editor/ui/Button";
import { IconBadge } from "@editor/ui/IconBadge";
import { Z_INDEX_TOAST } from "@editor/styles/zIndex";

export interface UnsavedChangesDialogProps {
  opened: boolean;
  saving?: boolean;
  onKeepWorking: () => void;
  onDiscard: () => void;
  /** Omit to hide the button, as when there is nothing this caller can save. */
  onSave?: () => void;
  onExport?: () => void;
  title?: string;
  body?: string;
  saveLabel?: string;
  keepWorkingLabel?: string;
  discardLabel?: string;
}

export function UnsavedChangesDialog({
  opened,
  saving = false,
  onKeepWorking,
  onDiscard,
  onSave,
  onExport,
  title,
  body,
  saveLabel,
  keepWorkingLabel,
  discardLabel,
}: UnsavedChangesDialogProps) {
  const { t } = useTranslation();
  const heading = title ?? t("unsavedChangesTitle", "Changes not applied");

  return (
    <Modal
      opened={opened}
      onClose={() => {
        if (!saving) onKeepWorking();
      }}
      centered
      size={rem(400)}
      radius="lg"
      padding="xl"
      withCloseButton={false}
      overlayProps={{ blur: 4, opacity: 0.4 }}
      transitionProps={{ transition: "pop", duration: 140 }}
      closeOnClickOutside={!saving}
      closeOnEscape={!saving}
      zIndex={Z_INDEX_TOAST}
    >
      <Modal.Title className="sr-only">{heading}</Modal.Title>
      <Stack align="center" gap="md">
        <IconBadge accent="amber" size="md">
          <Icon name="triangle-alert" size={22} />
        </IconBadge>

        <Stack gap={4} ta="center">
          <Text fw={600} size="lg">
            {heading}
          </Text>
          <Text size="sm" c="var(--c-text-muted)" lh={1.5}>
            {body ??
              t(
                "unsavedChangesBody",
                "Your edits in this view have not been applied to the document yet. Applying keeps them in the document; click Save afterwards to write the file to disk.",
              )}
          </Text>
        </Stack>

        <Stack gap="sm" w="100%" mt="xs">
          {onSave && (
            <Button
              fullWidth
              variant="primary"
              loading={saving}
              data-testid="unsaved-save"
              onClick={onSave}
            >
              {saveLabel ?? t("applyAndContinue", "Apply & Switch")}
            </Button>
          )}
          {onExport && (
            <Button
              fullWidth
              variant="primary"
              disabled={saving}
              onClick={onExport}
            >
              {t("exportAndContinue", "Export & Continue")}
            </Button>
          )}
          <Group grow gap="sm" wrap="nowrap">
            <Button
              variant="secondary"
              accent="neutral"
              disabled={saving}
              data-autofocus
              onClick={onKeepWorking}
            >
              {keepWorkingLabel ?? t("keepWorking", "Keep Editing")}
            </Button>
            <Button
              variant="secondary"
              accent="danger"
              disabled={saving}
              data-testid="unsaved-discard"
              onClick={onDiscard}
            >
              {discardLabel ?? t("discardChanges", "Discard & Switch")}
            </Button>
          </Group>
        </Stack>
      </Stack>
    </Modal>
  );
}

export default UnsavedChangesDialog;
