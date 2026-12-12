import { useLayoutEffect, useRef } from "react";
import { usePrintCapability } from "@embedpdf/plugin-print/react";
import { useViewer } from "@editor/contexts/ViewerContext";
import { useDocumentReady } from "@editor/components/viewer/hooks/useDocumentReady";

export interface PrintAPIBridgeProps {
  file?: File | Blob;
  url?: string | null;
  fileName?: string;
  canPrint?: boolean;
}

function isMacTauriDesktop(): boolean {
  if (typeof window === "undefined") return false;
  if (!("__TAURI_INTERNALS__" in window)) return false;
  return /mac/i.test(navigator.platform || navigator.userAgent);
}

async function loadPdfBytes(
  file?: File | Blob,
  url?: string | null,
): Promise<Uint8Array> {
  if (file) {
    return new Uint8Array(await file.arrayBuffer());
  }
  if (url) {
    const response = await fetch(url);
    if (!response.ok) {
      throw new Error(`Failed to load PDF for print (${response.status})`);
    }
    return new Uint8Array(await response.arrayBuffer());
  }
  throw new Error("No PDF source available for print");
}

/**
 * Connects the PDF print plugin to the shared ViewerContext.
 */
export function PrintAPIBridge({
  file,
  url,
  fileName,
  canPrint = false,
}: PrintAPIBridgeProps) {
  const { provides: print } = usePrintCapability();
  const { registerBridge } = useViewer();
  const documentReady = useDocumentReady();

  const allowed = useRef(canPrint);
  allowed.current = canPrint;

  useLayoutEffect(() => {
    if (documentReady && canPrint && (print || isMacTauriDesktop())) {
      registerBridge("print", {
        state: {},
        api: {
          print: () => {
            if (!allowed.current) return;
            if (isMacTauriDesktop()) {
              void (async () => {
                const { invoke } = await import("@tauri-apps/api/core");
                const bytes = await loadPdfBytes(file, url);
                await invoke("print_pdf_native", {
                  bytes: Array.from(bytes),
                  title: fileName ?? "document.pdf",
                });
              })().catch((error) => {
                console.error("[CAN PDF Print] Native print failed", error);
              });
              return;
            }
            print?.print();
          },
        },
      });
    }

    return () => {
      registerBridge("print", null);
    };
  }, [print, documentReady, registerBridge, canPrint, file, url, fileName]);

  return null;
}
