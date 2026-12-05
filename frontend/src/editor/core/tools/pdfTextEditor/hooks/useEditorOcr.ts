import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import apiClient from "@editor/services/apiClient";
import { ensureBackendReady } from "@editor/services/backendReadinessGuard";
import { assertFilesNotBlocked } from "@editor/services/policyFileGuard";
import { useEndpointEnabled } from "@editor/hooks/useEndpointConfig";
import { usePdfAccess } from "@editor/hooks/usePdfAccess";
import { useCreditCheck } from "@editor/hooks/useCreditCheck";
import { useToolResources } from "@editor/hooks/tools/shared/useToolResources";
import {
  buildOCRFormData,
  ocrOperationConfig,
  ocrResponseHandler,
} from "@editor/hooks/tools/ocr/useOCROperation";
import { defaultParameters } from "@editor/hooks/tools/ocr/useOCRParameters";
import { getAutoOcrLanguage } from "@editor/utils/languageMapping";
import { extractErrorMessage } from "@editor/utils/toolErrorHandler";
import { exportToBlob } from "@editor/tools/pdfTextEditor/util/exportPdf";
import { preloadFallbackFontBytes, emitFallbackTextObject } from "@editor/tools/pdfTextEditor/util/fallbackFont";
import { PdfiumPageRenderer } from "@editor/tools/pdfTextEditor/pdfium/PdfiumPageRenderer";
import {
  getSystemOcrStatus,
  isTauriDesktop,
  recognizeSystemOcr,
  type SystemOcrStatus,
} from "@editor/components/cans/nativeFiles";
import {
  assertEditorOcrAllowed,
  getEditorOcrBlockedReason,
} from "@editor/tools/pdfTextEditor/util/ocrProtection";
import type { EditorStore } from "@editor/tools/pdfTextEditor/store/EditorStore";
import type { FileId } from "@editor/types/file";

const OCR_ENDPOINT =
  (typeof ocrOperationConfig.endpoint === "function"
    ? ocrOperationConfig.endpoint(defaultParameters)
    : ocrOperationConfig.endpoint) ?? undefined;

interface EditorOcrOptions {
  store: EditorStore;
  fileName: string | null;
  fileId: FileId | null;
  onComplete: (file: File, isCurrent: () => boolean) => Promise<void>;
}

/** OCR the current editor bytes and only apply the result to the unchanged document. */
export function useEditorOcr({
  store,
  fileName,
  fileId,
  onComplete,
}: EditorOcrOptions) {
  const { t, i18n } = useTranslation();
  const { enabled } = useEndpointEnabled("ocr-pdf");
  usePdfAccess(fileId);
  const blockedReason = getEditorOcrBlockedReason(store.document, fileId, t);
  const { checkCredits } = useCreditCheck("ocr", OCR_ENDPOINT);
  const { extractZipFiles } = useToolResources();
  const [running, setRunning] = useState(false);
  const [nativeOcr, setNativeOcr] = useState<SystemOcrStatus | null>(null);
  const requestRef = useRef<AbortController | null>(null);
  const releaseLoadingRef = useRef<(() => void) | null>(null);
  const mountedRef = useRef(false);

  useEffect(() => {
    mountedRef.current = true;
    if (isTauriDesktop()) {
      void getSystemOcrStatus().then((status) => {
        if (mountedRef.current && status) setNativeOcr(status);
      });
    }
    return () => {
      mountedRef.current = false;
      requestRef.current?.abort();
      releaseLoadingRef.current?.();
      releaseLoadingRef.current = null;
      requestRef.current = null;
    };
  }, []);

  const runOcr = useCallback(async () => {
    const doc = store.document;
    const useNativeOcr = nativeOcr !== null && (!OCR_ENDPOINT || enabled !== true);
    if (
      !doc ||
      store.getState().loading ||
      requestRef.current ||
      (!useNativeOcr && (!OCR_ENDPOINT || enabled !== true))
    )
      return;
    const token = store.currentLoadToken;
    const position = store.savedPosition();
    const ownsDocument = () =>
      store.isCurrentLoad(token) && store.document === doc;
    const isSameDocument = () =>
      mountedRef.current && requestRef.current === request && ownsDocument();
    const isCurrent = () =>
      isSameDocument() && store.savedPosition() === position;
    const request = new AbortController();
    requestRef.current = request;
    releaseLoadingRef.current = () => {
      if (ownsDocument()) store.setLoading(false);
    };
    setRunning(true);
    store.setLoading(true);
    store.setProgress({
      stage: t("pdfTextEditor.inspector.ocrRunning", "Recognizing text..."),
      current: 0,
      total: 0,
    });
    const unsubscribe = store.subscribe(() => {
      if (!isCurrent()) request.abort();
    });

    try {
      assertEditorOcrAllowed(doc, fileId, t);
      assertFilesNotBlocked([fileId ?? undefined]);
      if (useNativeOcr && nativeOcr) {
        await preloadFallbackFontBytes();
        if (!isCurrent()) return;
        const lang = nativeOcr.languages.includes("chi_sim+eng")
          ? "chi_sim+eng"
          : (nativeOcr.languages[0] ?? "eng");
        const total = doc.pageCount;
        for (let pageIndex = 0; pageIndex < total; pageIndex++) {
          if (!isCurrent()) return;
          store.setProgress({
            stage: t("pdfTextEditor.inspector.ocrRunning", "Recognizing text..."),
            current: pageIndex,
            total,
          });
          const page = doc.page(pageIndex);
          const maxDim = Math.min(8192, nativeOcr.maxDimension || 4096);
          const scale = Math.max(
            0.5,
            Math.min(
              2,
              Math.sqrt(5_500_000 / Math.max(1, page.width * page.height)),
              maxDim / Math.max(1, page.width, page.height),
            ),
          );
          const image = await PdfiumPageRenderer.render(doc, page, scale);
          if (!isCurrent()) return;
          const lines = await recognizeSystemOcr(
            image.width,
            image.height,
            lang,
            image.data,
          );
          if (!isCurrent()) return;
          for (const line of lines) {
            const pdfX = line.x0 / scale;
            const lineHeight = Math.max(6, (line.y1 - line.y0) / scale);
            const pdfY = Math.max(
              0,
              page.height - line.y1 / scale + lineHeight * 0.15,
            );
            emitFallbackTextObject(
              doc,
              page,
              line.text,
              lineHeight * 0.85,
              { r: 0, g: 0, b: 0, a: 0 },
              pdfX,
              pdfY,
            );
          }
          if (lines.length > 0) page.markNeedsGenerate();
        }
        const { blob, filename } = await exportToBlob(doc, fileName);
        if (!isCurrent()) return;
        const outFile = new File([blob], fileName ?? filename, {
          type: "application/pdf",
        });
        assertFilesNotBlocked([fileId ?? undefined]);
        assertEditorOcrAllowed(doc, fileId, t);
        await onComplete(outFile, isCurrent);
        return;
      }
      if (!OCR_ENDPOINT) return;
      const creditError = await checkCredits(OCR_ENDPOINT);
      if (!isCurrent()) return;
      if (creditError) throw new Error(creditError);
      if (!(await ensureBackendReady(OCR_ENDPOINT))) {
        throw new Error(
          t(
            "backendHealth.offline",
            "Embedded backend is offline. Please try again shortly.",
          ),
        );
      }
      if (!isCurrent()) return;
      const { data } = await apiClient.get<{ languages: string[] }>(
        "/api/v1/ui-data/ocr-pdf",
        { signal: request.signal },
      );
      if (!isCurrent()) return;
      const available = data.languages.filter((language) => language !== "osd");
      const language =
        getAutoOcrLanguage(i18n.language).find((candidate) =>
          available.includes(candidate),
        ) ?? (available.includes("eng") ? "eng" : available[0]);
      if (!language)
        throw new Error(
          t(
            "pdfTextEditor.inspector.ocrNoLanguages",
            "No OCR languages are installed on the server.",
          ),
        );
      const { blob, filename } = await exportToBlob(doc, fileName);
      if (!isCurrent()) return;
      const input = new File([blob], fileName ?? filename, {
        type: "application/pdf",
      });
      assertFilesNotBlocked([fileId ?? undefined]);
      assertEditorOcrAllowed(doc, fileId, t);
      const response = await apiClient.post<Blob>(
        OCR_ENDPOINT,
        buildOCRFormData(
          { ...defaultParameters, languages: [language] },
          input,
        ),
        { responseType: "blob", timeout: 0, signal: request.signal },
      );
      if (!isCurrent()) return;
      const outputs = await ocrResponseHandler(
        response.data,
        [input],
        extractZipFiles,
      );
      if (!isCurrent()) return;
      const pdfs = outputs.filter((file) => file.type === "application/pdf");
      if (pdfs.length !== 1 || pdfs[0].size === 0) {
        throw new Error(
          t(
            "pdfTextEditor.inspector.ocrInvalidResult",
            "OCR did not return a PDF. Please try again.",
          ),
        );
      }
      assertFilesNotBlocked([fileId ?? undefined]);
      assertEditorOcrAllowed(doc, fileId, t);
      await onComplete(pdfs[0], isCurrent);
    } catch (error) {
      if (isSameDocument()) store.setError(extractErrorMessage(error));
    } finally {
      unsubscribe();
      if (isSameDocument()) {
        if (store.savedPosition() !== position)
          store.setError(
            t(
              "pdfTextEditor.inspector.ocrDocumentChanged",
              "The document changed while OCR was running. Run OCR again to include your latest changes.",
            ),
          );
        store.setLoading(false);
      }
      requestRef.current = null;
      releaseLoadingRef.current = null;
      if (mountedRef.current) setRunning(false);
    }
  }, [
    store,
    enabled,
    nativeOcr,
    fileId,
    fileName,
    checkCredits,
    i18n.language,
    extractZipFiles,
    onComplete,
    t,
  ]);

  return {
    runOcr,
    running,
    available: nativeOcr !== null ? true : enabled,
    blockedReason,
  };
}
