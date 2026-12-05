import { useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  Box,
  Center,
  Loader,
  Progress,
  ScrollArea,
  Stack,
  Text,
} from "@mantine/core";
import { useTranslation } from "react-i18next";
import { useEditorStore } from "@editor/tools/pdfTextEditor/hooks/useEditorStore";
import { ensurePageRead } from "@editor/tools/pdfTextEditor/hooks/useDocumentLoader";
import { EditorTopBar } from "@editor/tools/pdfTextEditor/components/EditorTopBar";
import { MobileEditorTopBar } from "@editor/tools/pdfTextEditor/components/MobileEditorTopBar";
import { MobileActionBar } from "@editor/tools/pdfTextEditor/components/MobileActionBar";
import { useIsMobile } from "@editor/hooks/useIsMobile";
import { Button } from "@editor/ui/Button";
import { Icon } from "@editor/ui/Icon";
import { fitToWidthScale } from "@editor/tools/pdfTextEditor/util/fitToWidth";
import { FindBar } from "@editor/tools/pdfTextEditor/components/FindBar";
import { useToolbarController } from "@editor/tools/pdfTextEditor/hooks/useToolbarController";
import { ZoomPill } from "@editor/tools/pdfTextEditor/components/ZoomPill";
import { MarqueeSelector } from "@editor/tools/pdfTextEditor/components/MarqueeSelector";
import { PageView } from "@editor/tools/pdfTextEditor/components/PageView";
import { EditTextCommand } from "@editor/tools/pdfTextEditor/commands/EditTextCommand";
import { ReflowWrapCommand } from "@editor/tools/pdfTextEditor/commands/ReflowWrapCommand";
import { MoveShapeCommand } from "@editor/tools/pdfTextEditor/commands/MoveShapeCommand";
import { InsertTextCommand } from "@editor/tools/pdfTextEditor/commands/InsertTextCommand";
import { InsertTableCommand } from "@editor/tools/pdfTextEditor/commands/InsertTableCommand";
import { MoveTextRunCommand } from "@editor/tools/pdfTextEditor/commands/MoveTextRunCommand";
import { SetImageTransformCommand } from "@editor/tools/pdfTextEditor/commands/SetImageTransformCommand";
import type {
  SelectionState,
  TextRange,
} from "@editor/tools/pdfTextEditor/types";
import type { EditorStore } from "@editor/tools/pdfTextEditor/store/EditorStore";

const DEFAULT_SCALE = 1.5;
const DESKTOP_FIT_PAD_PX = 64;
const MOBILE_FIT_PAD_PX = 16;
const VIRTUALIZE_THRESHOLD = 12;
const VIRTUAL_PAGE_GAP_PX = 20;
const ZOOM_DEBOUNCE_MS = 120;

// Custom workbench view: the contextual formatting toolbar as a bar across the
// top, then the scrollable pages stack with editable overlays beneath.
export function PageStage() {
  const { t } = useTranslation();
  const { store, state } = useEditorStore();
  const [selection, setSelection] = useState<SelectionState>(
    store.selection.value,
  );
  const [highlightedRunId, setHighlightedRunId] = useState<string | null>(
    store.selection.highlight.get(),
  );
  const [draggingFile, setDraggingFile] = useState(false);
  const [zoomPreviewScale, setZoomPreviewScale] = useState<number | null>(null);
  const dragCountRef = useRef(0);
  const stageRootRef = useRef<HTMLDivElement | null>(null);
  const scrollViewportRef = useRef<HTMLDivElement | null>(null);
  const isMobile = useIsMobile();

  const baseScale = state.renderScale || DEFAULT_SCALE;
  const zoomRatio = zoomPreviewScale !== null ? zoomPreviewScale / baseScale : 1;
  const isVirtualized = state.pages.length > VIRTUALIZE_THRESHOLD;

  const pageVirtualizer = useVirtualizer({
    count: isVirtualized ? state.pages.length : 0,
    getScrollElement: () => scrollViewportRef.current,
    estimateSize: (index) => {
      const page = state.pages[index];
      if (!page) return 800;
      return Math.round(page.height * baseScale) + VIRTUAL_PAGE_GAP_PX;
    },
    overscan: 2,
  });

  useEffect(() => {
    if (isVirtualized) {
      pageVirtualizer.measure();
    }
  }, [baseScale, isVirtualized, pageVirtualizer]);

  const pageHandlers = useMemo(() => pageViewHandlers(store), [store]);

  useEffect(() => store.selection.subscribe(setSelection), [store]);
  useEffect(
    () => store.selection.highlight.subscribe(setHighlightedRunId),
    [store],
  );

  // Ctrl/Cmd+wheel previews zoom with GPU transform at 60fps around the cursor,
  // then commits the full-resolution PDFium raster once scrolling pauses.
  useEffect(() => {
    const el = stageRootRef.current;
    if (!el) return;
    let pendingRaf = 0;
    let commitTimer: ReturnType<typeof setTimeout> | null = null;
    let accumulatedDelta = 0;
    let lastClientX = 0;
    let lastClientY = 0;
    let activeTargetScale: number | null = null;

    const flushZoomPreview = () => {
      pendingRaf = 0;
      const currentBase = store.getState().renderScale || DEFAULT_SCALE;
      const prevScale = activeTargetScale ?? currentBase;
      const step = accumulatedDelta * 0.1;
      accumulatedDelta = 0;
      const nextScale = Math.min(
        4,
        Math.max(0.25, +(prevScale + step).toFixed(2)),
      );
      if (nextScale === prevScale) return;

      const vp = scrollViewportRef.current;
      if (vp) {
        const rect = vp.getBoundingClientRect();
        const cursorX = lastClientX - rect.left;
        const cursorY = lastClientY - rect.top;
        const factor = nextScale / prevScale;
        vp.scrollTop = Math.max(0, (vp.scrollTop + cursorY) * factor - cursorY);
        vp.scrollLeft = Math.max(
          0,
          (vp.scrollLeft + cursorX) * factor - cursorX,
        );
      }

      activeTargetScale = nextScale;
      setZoomPreviewScale(nextScale);

      if (commitTimer) clearTimeout(commitTimer);
      commitTimer = setTimeout(() => {
        commitTimer = null;
        const committed = activeTargetScale;
        activeTargetScale = null;
        setZoomPreviewScale(null);
        if (committed !== null) {
          store.setRenderScale(committed);
        }
      }, ZOOM_DEBOUNCE_MS);
    };

    const onWheel = (e: WheelEvent) => {
      if (!(e.ctrlKey || e.metaKey)) return;
      e.preventDefault();
      lastClientX = e.clientX;
      lastClientY = e.clientY;
      accumulatedDelta += e.deltaY < 0 ? 1 : -1;

      if (!pendingRaf) {
        pendingRaf = requestAnimationFrame(flushZoomPreview);
      }
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => {
      if (pendingRaf) cancelAnimationFrame(pendingRaf);
      if (commitTimer) clearTimeout(commitTimer);
      el.removeEventListener("wheel", onWheel);
    };
  }, [store, state.hasDocument, state.loading]);

  // The strip carries undo/redo plus the contextual formatting group. The
  // inspector derives from the same controller, so both surfaces read one
  // source of truth.
  const controller = useToolbarController(store, state, selection);

  const lastFitRef = useRef<{
    doc: object;
    width: number;
    scale: number;
  } | null>(null);
  const firstPageWidth = state.pages[0]?.width;
  useEffect(() => {
    const doc = store.document;
    const stage = stageRootRef.current;
    if (!isMobile || !doc || !stage || !firstPageWidth) return;
    const fit = () => {
      const width = stage.clientWidth;
      if (!width) return;
      const last = lastFitRef.current;
      // Refit on rotate/resize only while the user has not zoomed away from the fit.
      if (
        last?.doc === doc &&
        (last.width === width || store.getState().renderScale !== last.scale)
      ) {
        return;
      }
      const scale = fitToWidthScale(width, firstPageWidth, MOBILE_FIT_PAD_PX);
      lastFitRef.current = { doc, width, scale };
      store.setRenderScale(scale);
    };
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(stage);
    return () => observer.disconnect();
  }, [isMobile, firstPageWidth, store]);

  const topBar = isMobile ? (
    <MobileEditorTopBar
      controller={controller}
      hasDocument={state.hasDocument}
      dirty={state.dirty}
    />
  ) : (
    <EditorTopBar
      controller={controller}
      hasDocument={state.hasDocument}
      dirty={state.dirty}
      addTextArmed={state.mode === "addText"}
      addTableArmed={state.mode === "addTable"}
      onToggleAddTable={() =>
        store.setMode(
          store.getState().mode === "addTable" ? "select" : "addTable",
        )
      }
      onToggleAddText={() =>
        store.setMode(
          store.getState().mode === "addText" ? "select" : "addText",
        )
      }
      findOpen={state.findOpen}
      onToggleFind={() => store.setFindOpen(!store.getState().findOpen)}
      onShowHelp={() => store.setHelpOpen(true)}
    />
  );

  if (!state.hasDocument && !state.loading) {
    return (
      <Stack gap={0} h="100%" style={{ overflow: "hidden" }}>
        {topBar}
        <Center
          style={{ flex: 1, minHeight: 0 }}
          data-testid="pdf-editor-stage-empty"
        >
          <Stack align="center" gap="xs" px="md">
            <Text c="dimmed">
              {t("pdfTextEditor.stage.noDocument", "No document loaded.")}
            </Text>
            {isMobile ? (
              <Button
                size="xl"
                leftSection={<Icon name="file-up" size={22} />}
                onClick={() =>
                  document
                    .querySelector<HTMLInputElement>(
                      '[data-testid="pdf-editor-file-input"]',
                    )
                    ?.click()
                }
                data-testid="pdf-editor-mobile-open"
              >
                {t("pdfTextEditor.mobile.openPdf", "Open a PDF")}
              </Button>
            ) : (
              <Text c="dimmed" size="sm">
                {t(
                  "pdfTextEditor.stage.pickPrompt",
                  "Pick a PDF from the Files panel on the left to begin editing.",
                )}
              </Text>
            )}
          </Stack>
        </Center>
      </Stack>
    );
  }

  // Loading overlay is layered on TOP of the pages stack: PageView's
  // IntersectionObserver only fires when PageView is mounted.
  const showLoading =
    state.loading || (state.hasDocument && !state.firstPageRendered);
  const p = state.progress;
  const percent =
    p && p.total > 0 ? Math.round((p.current / p.total) * 100) : null;
  const stageLabel =
    p?.stage ??
    (state.hasDocument
      ? t("pdfTextEditor.stage.renderingPreview", "Rendering preview")
      : t("pdfTextEditor.stage.loadingDocument", "Loading document"));

  const renderPageItem = (page: (typeof state.pages)[number]) =>
    store.document ? (
      <PageView
        key={page.pageIndex}
        document={store.document}
        store={store}
        page={page}
        scale={baseScale}
        widthMode={state.widthMode}
        showRulers={state.showRulers}
        selectedRunIds={selection.runIds}
        selectedImageIds={selection.imageIds}
        selectedShapeIds={selection.shapeIds}
        highlightedRunId={highlightedRunId}
        selectedTextRange={selection.textRange}
        {...pageHandlers}
      />
    ) : null;

  return (
    <Stack gap={0} h="100%" style={{ overflow: "hidden" }}>
      {topBar}
      {state.findOpen && state.hasDocument && (
        <FindBar
          store={store}
          pages={state.pages}
          onClose={() => store.setFindOpen(false)}
        />
      )}
      <Box
        pos="relative"
        ref={stageRootRef}
        style={{ flex: 1, minHeight: 0 }}
        // Each handler stops the event: the workbench wraps this stage and would
        // otherwise also add the dropped file to the workspace.
        onDragEnter={(e) => {
          e.stopPropagation();
          if (Array.from(e.dataTransfer?.types ?? []).includes("Files")) {
            dragCountRef.current += 1;
            setDraggingFile(true);
          }
        }}
        onDragOver={(e) => {
          e.stopPropagation();
          if (Array.from(e.dataTransfer?.types ?? []).includes("Files")) {
            e.preventDefault();
          }
        }}
        onDragLeave={(e) => {
          e.stopPropagation();
          dragCountRef.current = Math.max(0, dragCountRef.current - 1);
          if (dragCountRef.current === 0) setDraggingFile(false);
        }}
        onDrop={(e) => {
          // ALWAYS claim the drop: without preventDefault the browser navigates
          // the tab to the dropped file, discarding the editor.
          e.preventDefault();
          e.stopPropagation();
          dragCountRef.current = 0;
          setDraggingFile(false);
          const files = e.dataTransfer?.files;
          if (!files || files.length === 0) return;
          const pdf = Array.from(files).find(
            (f) => f.type === "application/pdf" || /\.pdf$/i.test(f.name),
          );
          if (!pdf) return;
          const input = document.querySelector<HTMLInputElement>(
            '[data-testid="pdf-editor-file-input"]',
          );
          if (!input) return;
          const dt = new DataTransfer();
          dt.items.add(pdf);
          input.files = dt.files;
          input.dispatchEvent(new Event("change", { bubbles: true }));
        }}
      >
        {draggingFile && (
          <Center
            pos="absolute"
            top={0}
            left={0}
            right={0}
            bottom={0}
            style={{
              background: "rgba(0, 100, 200, 0.08)",
              border: "3px dashed rgba(0, 100, 200, 0.4)",
              zIndex: 200,
              pointerEvents: "none",
            }}
            data-testid="pdf-editor-drop-overlay"
          >
            <Stack align="center" gap="xs">
              <Text fw={600} size="lg">
                {t("pdfTextEditor.drop.title", "Drop a PDF to open")}
              </Text>
              <Text size="sm" c="dimmed">
                {t(
                  "pdfTextEditor.drop.hint",
                  "Releases on the editor stage replace any open document.",
                )}
              </Text>
            </Stack>
          </Center>
        )}
        {showLoading && (
          <Center
            pos="absolute"
            top={0}
            left={0}
            right={0}
            bottom={0}
            style={{
              background: "rgba(255,255,255,0.9)",
              zIndex: 100,
            }}
            data-testid="pdf-editor-stage-loading"
          >
            <Stack align="center" gap="sm" w={320}>
              <Loader size="md" />
              <Text fw={500}>{stageLabel}</Text>
              {percent !== null ? (
                <Progress
                  value={percent}
                  w="100%"
                  size="sm"
                  data-testid="pdf-editor-load-progress"
                  aria-label={t(
                    "pdfTextEditor.stage.loadingProgress",
                    "Loading progress",
                  )}
                />
              ) : (
                <Progress
                  value={100}
                  animated
                  w="100%"
                  size="sm"
                  data-testid="pdf-editor-load-progress"
                  aria-label={t(
                    "pdfTextEditor.stage.loadingProgress",
                    "Loading progress",
                  )}
                />
              )}
              {p && p.total > 0 && (
                <Text size="xs" c="dimmed">
                  {p.current} / {p.total}
                </Text>
              )}
            </Stack>
          </Center>
        )}
        <MarqueeSelector store={store} />
        <ScrollArea
          h="100%"
          type="auto"
          viewportRef={scrollViewportRef}
          data-testid="pdf-editor-stage"
        >
          <Box
            py={isMobile ? "sm" : "lg"}
            onPointerDown={(e) => {
              // Shift means "extend" here (shift-click) and Ctrl/Cmd+Shift
              // starts the marquee: neither may wipe what it is about to add
              // to. A plain press on bare page still clears.
              if (e.shiftKey) return;
              store.selection.clear();
            }}
            style={
              zoomRatio !== 1
                ? {
                    transform: `scale(${zoomRatio})`,
                    transformOrigin: "top center",
                    willChange: "transform",
                  }
                : undefined
            }
            data-testid="pdf-editor-pages"
          >
            {isVirtualized ? (
              <Box
                pos="relative"
                w="100%"
                style={{ height: pageVirtualizer.getTotalSize() }}
              >
                {pageVirtualizer.getVirtualItems().map((vItem) => {
                  const page = state.pages[vItem.index];
                  if (!page || !store.document) return null;
                  return (
                    <Box
                      key={page.pageIndex}
                      pos="absolute"
                      top={0}
                      left={0}
                      w="100%"
                      style={{
                        transform: `translateY(${vItem.start}px)`,
                        display: "flex",
                        justifyContent: "center",
                      }}
                    >
                      {renderPageItem(page)}
                    </Box>
                  );
                })}
              </Box>
            ) : (
              <Stack gap={isMobile ? "sm" : "lg"} align="center">
                {state.pages.map((page) => renderPageItem(page))}
              </Stack>
            )}
          </Box>
        </ScrollArea>
        {state.hasDocument && (
          <ZoomPill
            store={store}
            renderScale={zoomPreviewScale ?? state.renderScale}
            pages={state.pages}
            fitPaddingPx={isMobile ? MOBILE_FIT_PAD_PX : DESKTOP_FIT_PAD_PX}
            compact={isMobile}
          />
        )}
      </Box>
      {isMobile && state.hasDocument && (
        <MobileActionBar
          store={store}
          controller={controller}
          addTextArmed={state.mode === "addText"}
          addTableArmed={state.mode === "addTable"}
          findOpen={state.findOpen}
        />
      )}
    </Stack>
  );
}

/**
 * The page views' handlers, made once per store: PageView is memoised, so a
 * handler made per render would re-render every page on any store change.
 * They read the store when called, never state captured at render.
 */
function pageViewHandlers(store: EditorStore) {
  return {
    onSelectRun: (runId: string, shiftKey: boolean) => {
      if (shiftKey) store.selection.toggle(runId);
      else store.selection.selectOne(runId);
    },
    onSelectRunText: (runId: string, range: TextRange | null) =>
      store.selection.setTextRange(runId, range),
    onSelectImage: (imageId: string) => store.selection.selectImage(imageId),
    onSelectShape: (shapeId: string, extend: boolean) => {
      if (extend) store.selection.toggleShape(shapeId);
      else store.selection.selectShape(shapeId);
    },
    onMoveShape: (
      pageIndex: number,
      shapeId: string,
      dx: number,
      dy: number,
    ) => {
      store.dispatch(new MoveShapeCommand({ pageIndex, shapeId, dx, dy }));
      store.selection.selectShape(shapeId);
    },
    onEditRun: (pageIndex: number, runId: string, nextText: string) => {
      // contentEditable can fire several input events per keystroke burst.
      const current = store.document?.page(pageIndex).findRun(runId);
      if (current && current.text === nextText) return;
      store.dispatch(new EditTextCommand({ pageIndex, runId, nextText }));
    },
    onMoveRun: (pageIndex: number, runId: string, dx: number, dy: number) => {
      store.dispatch(new MoveTextRunCommand({ pageIndex, runId, dx, dy }));
    },
    onWrapRun: (pageIndex: number, runId: string, maxWidthPt: number) => {
      store.dispatch(new ReflowWrapCommand({ pageIndex, runId, maxWidthPt }));
    },
    onResizeRun: (pageIndex: number, runId: string, widthPt: number) => {
      store.dispatch(
        new ReflowWrapCommand({
          pageIndex,
          runId,
          maxWidthPt: widthPt,
          explicit: true,
        }),
      );
    },
    onPageClick: (pageIndex: number, pageX: number, pageY: number) => {
      const { mode } = store.getState();
      if (mode === "addTable") {
        const cmd = new InsertTableCommand({
          pageIndex,
          x: pageX,
          y: pageY,
          width: 360,
          height: 24 * 3,
          rows: 3,
          cols: 3,
        });
        store.dispatch(cmd);
        store.setMode("select");
        return;
      }
      if (mode !== "addText") return;
      const cmd = new InsertTextCommand({
        pageIndex,
        x: pageX,
        y: pageY,
        text: "New text",
      });
      store.dispatch(cmd);
      if (cmd.insertedRunId) store.selection.selectOne(cmd.insertedRunId);
      store.setMode("select");
    },
    onTransformImage: (
      pageIndex: number,
      imageId: string,
      nextBounds: { x: number; y: number; width: number; height: number },
    ) => {
      store.dispatch(
        new SetImageTransformCommand({ pageIndex, imageId, nextBounds }),
      );
    },
    onFirstVisible: (pageIndex: number) => ensurePageRead(store, pageIndex),
    onFirstRendered: (pageIndex: number) => {
      if (pageIndex === 0) store.markFirstPageRendered();
    },
  };
}
