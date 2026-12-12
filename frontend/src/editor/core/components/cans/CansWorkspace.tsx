import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  useFileContext,
  useFileActions,
} from "@editor/contexts/file/fileHooks";
import { useFileHandler } from "@editor/hooks/useFileHandler";
import {
  useNavigationActions,
  useNavigationGuard,
  useNavigationState,
} from "@editor/contexts/NavigationContext";
import { useToolWorkflow } from "@editor/contexts/ToolWorkflowContext";
import { useViewer } from "@editor/contexts/ViewerContext";
import { useEditorSession } from "@editor/tools/pdfTextEditor/store/EditorSession";
import { downloadFile } from "@editor/services/downloadService";
import { Icon } from "@editor/ui/Icon";
import Workbench from "@editor/components/layout/Workbench";
import RightSidebar from "@editor/components/tools/RightSidebar";
import NavigationWarningModal from "@editor/components/shared/NavigationWarningModal";
import { UnsavedChangesDialog } from "@editor/components/shared/UnsavedChangesDialog";
import { useCansModeWorkflow } from "@editor/components/cans/useCansModeWorkflow";
import { usePreferences } from "@editor/contexts/PreferencesContext";
import {
  invokeTauri,
  isTauriDesktop,
  loadRecentFiles,
  readLocalPdfFile,
  recordRecentFile,
  removeRecentFile,
  subscribeOpenPdfEvents,
  takePendingOpenPdfPaths,
  writeLocalPdfAtomic,
  type RecentPdfEntry,
} from "@editor/components/cans/nativeFiles";
import "@editor/components/cans/workspace.css";

/** Workspace chrome delegates edits, history and exports to Stirling. */
interface CansPluginEntry {
  id: string;
  name: string;
  version?: string;
  description?: string;
  capabilities?: string[];
  enabled: boolean;
  transport: { type: "http"; endpoint: string; method?: string } | { type: "cli"; command: string };
}

export function CansWorkspace() {
  const { t } = useTranslation();
  const { activeFiles, selectors } = useFileContext();
  const { actions: fileActions } = useFileActions();
  const { addFiles } = useFileHandler();
  const { actions } = useNavigationActions();
  const {
    requestNavigation,
    hasUnsavedChanges,
    setHasUnsavedChanges,
    navigationWarningHandlersRef,
  } = useNavigationGuard();
  const { workbench } = useNavigationState();
  const { handleToolSelect, selectedToolKey } = useToolWorkflow();
  const viewer = useViewer();
  const editor = useEditorSession();
  const { updatePreference } = usePreferences();
  const picker = useRef<HTMLInputElement>(null);
  const pluginPicker = useRef<HTMLInputElement>(null);
  const [opening, setOpening] = useState(false);
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState("");
  const [dragOver, setDragOver] = useState(false);
  const [pluginsOpen, setPluginsOpen] = useState(false);
  const [plugins, setPlugins] = useState<CansPluginEntry[]>([]);
  const [activeDiskPath, setActiveDiskPath] = useState<string | null>(null);
  const [recentFiles, setRecentFiles] = useState<RecentPdfEntry[]>(() =>
    loadRecentFiles(),
  );
  const isDesktop = isTauriDesktop();
  const activeId = editor ? editor.fileId : viewer.activeFileId;
  const file =
    activeFiles.find((item) => item.fileId === activeId) ??
    (editor ? undefined : activeFiles[0]);
  const currentName = editor?.fileName ?? file?.name;
  const hasFiles = activeFiles.length > 0;
  const modeWorkflow = useCansModeWorkflow({
    hasFiles,
    saving,
    hasUnsavedChanges,
    setHasUnsavedChanges,
    navigationWarningHandlersRef,
    requestNavigation,
    onError: setNotice,
  });
  const { markSavedToDisk } = modeWorkflow;
  useEffect(() => {
    document.documentElement.dataset.cans = "true";
    updatePreference("theme", "light");
    return () => {
      delete document.documentElement.dataset.cans;
    };
  }, [updatePreference]);
  useEffect(() => {
    document.title = currentName ? `${currentName} — CAN PDF` : "CAN PDF";
  }, [currentName]);
  useEffect(() => {
    if (!isDesktop) return;
    void invokeTauri<CansPluginEntry[]>("list_plugins")
      .then((list) => {
        if (Array.isArray(list)) setPlugins(list);
      })
      .catch(() => {});
  }, [isDesktop]);
  const openFiles = useCallback(
    async (files: File[], diskPath: string | null = null) => {
      if (!files.length || opening) return;
      if (files.some((item) => !item.name.toLowerCase().endsWith(".pdf"))) {
        setNotice(t("cans.pdfOnly", "请选择 PDF 文件。"));
        return;
      }
      if (editor?.pickDiskFile && files.length === 1) {
        setActiveDiskPath(diskPath);
        if (diskPath) {
          setRecentFiles(recordRecentFile(diskPath, files[0]?.name));
        }
        editor.pickDiskFile(files[0]);
        return;
      }
      requestNavigation(() => {
        setActiveDiskPath(diskPath);
        if (diskPath) {
          setRecentFiles(recordRecentFile(diskPath, files[0]?.name));
        }
        setOpening(true);
        setNotice("");
        markSavedToDisk();
        void addFiles(files)
          .then(() => actions.setWorkbench("viewer"))
          .catch((error) => setNotice(String(error)))
          .finally(() => setOpening(false));
      });
    },
    [
      actions,
      addFiles,
      editor,
      markSavedToDisk,
      opening,
      requestNavigation,
      t,
    ],
  );
  const openingRef = useRef(false);
  const queuedOpenPathsRef = useRef<string[]>([]);
  const openDiskPathsRef = useRef<(paths: string[]) => Promise<void>>(
    async () => {},
  );
  const openDiskPaths = useCallback(
    async (paths: string[]) => {
      const normalized = paths.filter((item) => item.trim().length > 0);
      if (normalized.length === 0) return;
      if (openingRef.current) {
        queuedOpenPathsRef.current.push(...normalized);
        return;
      }
      openingRef.current = true;
      setOpening(true);
      setNotice("");
      try {
        const opened: Array<{ path: string; file: File }> = [];
        for (const path of normalized) {
          const diskFile = await readLocalPdfFile(path);
          opened.push({ path, file: diskFile });
        }
        if (opened.length === 0) return;
        let latestRecent: RecentPdfEntry[] = [];
        for (const item of opened) {
          latestRecent = recordRecentFile(item.path, item.file.name);
        }
        setRecentFiles(latestRecent);
        if (editor?.pickDiskFile && opened.length === 1) {
          setActiveDiskPath(opened[0].path);
          editor.pickDiskFile(opened[0].file);
          return;
        }
        const primaryPath = opened[opened.length - 1].path;
        const diskFiles = opened.map((item) => item.file);
        requestNavigation(() => {
          setActiveDiskPath(primaryPath);
          markSavedToDisk();
          void addFiles(diskFiles)
            .then(() => actions.setWorkbench("viewer"))
            .catch((error) => setNotice(String(error)));
        });
      } catch (error) {
        setNotice(error instanceof Error ? error.message : String(error));
      } finally {
        openingRef.current = false;
        setOpening(false);
        if (queuedOpenPathsRef.current.length > 0) {
          const next = queuedOpenPathsRef.current.splice(0);
          void openDiskPathsRef.current(next);
        }
      }
    },
    [
      actions,
      addFiles,
      editor,
      markSavedToDisk,
      requestNavigation,
    ],
  );
  openDiskPathsRef.current = openDiskPaths;
  const openDiskPath = useCallback(
    async (path: string) => {
      await openDiskPaths([path]);
    },
    [openDiskPaths],
  );
  useEffect(() => {
    if (!isDesktop) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;

    void (async () => {
      try {
        const stop = await subscribeOpenPdfEvents((paths) => {
          if (!disposed && paths.length > 0) {
            void openDiskPathsRef.current(paths);
          }
        });
        if (disposed) {
          stop();
          return;
        }
        unlisten = stop;
        const pending = await takePendingOpenPdfPaths();
        if (!disposed && pending.length > 0) {
          void openDiskPathsRef.current(pending);
        }
      } catch {
        /* ignore desktop open-file bridge errors */
      }
    })();

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [isDesktop]);
  const save = useCallback(async (): Promise<boolean> => {
    if ((!file && !editor) || saving) return false;
    setSaving(true);
    setNotice("");
    try {
      if (editor && (!isDesktop || !activeDiskPath)) {
        editor.download();
        modeWorkflow.markSavedToDisk();
        return true;
      }
      const { ok, committed } = await modeWorkflow.commitCurrentModeToMemory();
      if (!ok) {
        throw new Error(t("cans.saveFromViewer", "请先应用当前修改后再保存。"));
      }
      const latestFiles = selectors?.getFiles?.() ?? activeFiles;
      const latestFile =
        latestFiles.find((item) => item.fileId === activeId) ??
        latestFiles[0] ??
        file;
      let blob: Blob;
      const filename = latestFile?.name ?? currentName ?? "document.pdf";
      if (!committed && workbench === "viewer" && viewer.exportActions?.saveAsCopy) {
        const bytes = await viewer.exportActions.saveAsCopy();
        if (bytes) {
          blob = new Blob([bytes], { type: "application/pdf" });
        } else if (latestFile) {
          blob = latestFile;
        } else {
          throw new Error(t("cans.notReady", "文档尚未准备好，请稍后重试。"));
        }
      } else if (latestFile) {
        blob = latestFile;
      } else {
        throw new Error(t("cans.notReady", "文档尚未准备好，请稍后重试。"));
      }
      if (isDesktop && activeDiskPath) {
        await writeLocalPdfAtomic(activeDiskPath, blob);
        modeWorkflow.markSavedToDisk();
        setNotice(t("cans.savedToFile", "已保存到原文件。"));
        return true;
      }
      await downloadFile({ data: blob, filename });
      modeWorkflow.markSavedToDisk();
      setNotice(
        t("cans.downloadStarted", "已生成 PDF 下载，请确认文件已保存。"),
      );
      return true;
    } catch (error) {
      setNotice(error instanceof Error ? error.message : String(error));
      return false;
    } finally {
      setSaving(false);
    }
  }, [
    activeDiskPath,
    activeFiles,
    activeId,
    currentName,
    editor,
    file,
    isDesktop,
    modeWorkflow,
    saving,
    selectors,
    t,
    viewer.exportActions,
    workbench,
  ]);
  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => setNotice(""), 4000);
    return () => clearTimeout(timer);
  }, [notice]);
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (
        event.isComposing ||
        event.keyCode === 229 ||
        !(event.ctrlKey || event.metaKey) ||
        event.altKey ||
        (event.target as HTMLElement)?.closest('[role="dialog"]')
      )
        return;
      const isInput =
        (event.target as HTMLElement)?.isContentEditable ||
        /^(INPUT|TEXTAREA)$/.test((event.target as HTMLElement)?.tagName || "");
      if (event.code === "KeyO" && !isInput) {
        event.preventDefault();
        picker.current?.click();
      }
      if (event.code === "KeyS" && !editor) {
        event.preventDefault();
        void save();
      }
      if (event.code === "KeyE" && !isInput && hasFiles) {
        event.preventDefault();
        if (selectedToolKey === "pdfTextEditor") {
          void modeWorkflow.switchMode(() => {
            actions.setSelectedTool(null);
            actions.setWorkbench("viewer");
          });
        } else {
          void modeWorkflow.switchMode(() => handleToolSelect("pdfTextEditor"));
        }
      }
      if (event.code === "KeyW" && !isInput && hasFiles) {
        event.preventDefault();
        modeWorkflow.requestClose(() => {
          if (file) {
            void fileActions
              .removeFiles([file.fileId])
              .catch((error) => setNotice(String(error)));
          }
          setActiveDiskPath(null);
          actions.setSelectedTool(null);
          actions.setWorkbench("viewer");
        });
      }
      if (
        event.code === "KeyF" &&
        !isInput &&
        hasFiles &&
        selectedToolKey !== "pdfTextEditor"
      ) {
        event.preventDefault();
        viewer.searchInterfaceActions?.open?.();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    actions,
    editor,
    file,
    fileActions,
    handleToolSelect,
    hasFiles,
    modeWorkflow,
    save,
    selectedToolKey,
    viewer.searchInterfaceActions,
  ]);
  const changeView = (view: "viewer" | "pageEditor") =>
    void modeWorkflow.switchMode(() => {
      actions.setSelectedTool(null);
      actions.setWorkbench(view);
    });
  return (
    <div
      className="cans-workspace"
      data-empty={!hasFiles}
      onDropCapture={() => setDragOver(false)}
      onDragOver={(event) => {
        if (event.dataTransfer.types.includes("Files")) {
          event.preventDefault();
          setDragOver(true);
        }
      }}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null))
          setDragOver(false);
      }}
      onDrop={(event) => {
        if (event.defaultPrevented) return;
        event.preventDefault();
        setDragOver(false);
        void openFiles(Array.from(event.dataTransfer.files));
      }}
    >
      <input
        ref={picker}
        type="file"
        accept="application/pdf,.pdf"
        hidden
        onChange={(event) => {
          const files = Array.from(event.currentTarget.files ?? []);
          event.currentTarget.value = "";
          void openFiles(files);
        }}
      />
      <input
        ref={pluginPicker}
        type="file"
        accept="application/json,.json"
        hidden
        onChange={async (event) => {
          const picked = event.currentTarget.files?.[0];
          event.currentTarget.value = "";
          if (!picked) return;
          try {
            const rawJson = await picked.text();
            const next = await invokeTauri<CansPluginEntry[]>("install_plugin_json", {
              rawJson,
            });
            setPlugins(next ?? []);
          } catch (error) {
            setNotice(String(error));
          }
        }}
      />
      <header
        className="cans-titlebar"
        data-macos={
          isDesktop &&
          typeof navigator !== "undefined" &&
          /Mac/i.test(navigator.platform || navigator.userAgent)
            ? "true"
            : undefined
        }
        data-tauri-drag-region
        onDoubleClick={(event) => {
          const target = event.target as HTMLElement | null;
          if (
            isDesktop &&
            target &&
            !target.closest("button, input, a, [role='tab']")
          ) {
            void invokeTauri("app_toggle_maximize");
          }
        }}
      >
        <span className="cans-wordmark">CAN PDF</span>
        {hasFiles && activeFiles.length > 1 && (
          <div
            className="cans-tabs"
            role="tablist"
            aria-label={t("cans.openTabs", "已打开文档")}
          >
            {activeFiles.map((tabFile, index) => {
              const isActive = tabFile.fileId === activeId;
              return (
                <div
                  key={tabFile.fileId}
                  className="cans-tab"
                  data-active={isActive}
                >
                  <button
                    type="button"
                    role="tab"
                    aria-selected={isActive}
                    className="cans-tab-btn"
                    title={tabFile.name}
                    onClick={() => {
                      if (isActive) return;
                      if (editor?.pickFile) {
                        setActiveDiskPath(null);
                        editor.pickFile(tabFile);
                      } else {
                        viewer.setActiveFileIndex?.(index);
                      }
                    }}
                  >
                    <span>{tabFile.name}</span>
                  </button>
                  <button
                    type="button"
                    className="cans-tab-close"
                    aria-label={t("cans.closeTab", "关闭标签页 {{name}}", {
                      name: tabFile.name,
                    })}
                    onClick={() =>
                      modeWorkflow.requestClose(() => {
                        void fileActions
                          .removeFiles([tabFile.fileId])
                          .catch((error) => setNotice(String(error)));
                      })
                    }
                  >
                    <Icon name="x" size={12} />
                  </button>
                </div>
              );
            })}
          </div>
        )}
        {hasFiles && (
          <>
            <span className="cans-file">
              <Icon name="file-text" size={14} />
              <span>{editor?.fileName ?? file?.name}</span>
              <button
                aria-label={t("cans.closeFile", "关闭文档")}
                onClick={() =>
                  modeWorkflow.requestClose(() => {
                    if (file)
                      void fileActions
                        .removeFiles([file.fileId])
                        .catch((error) => setNotice(String(error)));
                    setActiveDiskPath(null);
                    actions.setSelectedTool(null);
                    actions.setWorkbench("viewer");
                  })
                }
              >
                <Icon name="x" size={12} />
              </button>
            </span>
            <div className="cans-file-actions">
              <button
                aria-label={t("cans.open", "打开文件")}
                title={t("cans.open", "打开文件")}
                disabled={opening}
                onClick={() => picker.current?.click()}
              >
                <Icon name="folder-open" size={15} />
              </button>
              <button
                type="button"
                aria-label={t("cans.print", "打印")}
                title={t("cans.printHint", "打印 (⌘P)")}
                onClick={() => {
                  if (viewer.printActions?.print) {
                    viewer.printActions.print();
                    return;
                  }
                  if (
                    isDesktop &&
                    file &&
                    typeof navigator !== "undefined" &&
                    /Mac/i.test(navigator.platform || navigator.userAgent)
                  ) {
                    void file
                      .arrayBuffer()
                      .then((buf) =>
                        invokeTauri("print_pdf_native", {
                          bytes: Array.from(new Uint8Array(buf)),
                          title: currentName ?? "document.pdf",
                        }),
                      )
                      .catch((error) => setNotice(String(error)));
                  }
                }}
              >
                <Icon name="printer" size={15} />
                {t("cans.print", "打印")}
              </button>
              <button
                className="cans-save"
                disabled={saving}
                onClick={() => void save()}
              >
                <Icon name="download" size={15} />
                {t("cans.save", "保存")}
              </button>
            </div>
          </>
        )}
        {isDesktop && hasFiles && (
          <button
            type="button"
            className="cans-plugins-btn"
            onClick={async () => {
              setPluginsOpen(true);
              try {
                const list = await invokeTauri<CansPluginEntry[]>("list_plugins");
                setPlugins(list ?? []);
              } catch (error) {
                setNotice(String(error));
              }
            }}
          >
            {t("cans.plugins", "插件")}
          </button>
        )}
        {isDesktop &&
          !(
            typeof navigator !== "undefined" &&
            /Mac/i.test(navigator.platform || navigator.userAgent)
          ) && (
          <div className="cans-window-controls">
            <button
              aria-label={t("cans.minimize", "最小化")}
              title={t("cans.minimize", "最小化")}
              onClick={() => void invokeTauri("app_minimize")}
            >
              <Icon name="minus" size={14} />
            </button>
            <button
              aria-label={t("cans.toggleMaximize", "最大化或还原")}
              title={t("cans.toggleMaximize", "最大化或还原")}
              onClick={() => void invokeTauri("app_toggle_maximize")}
            >
              <Icon name="square" size={12} />
            </button>
            <button
              className="cans-window-close"
              aria-label={t("cans.close", "关闭")}
              title={t("cans.close", "关闭")}
              onClick={() => {
                modeWorkflow.requestClose(() => {
                  void invokeTauri("app_close");
                });
              }}
            >
              <Icon name="x" size={15} />
            </button>
          </div>
        )}
      </header>
      {!hasFiles ? (
        <main className="cans-welcome">
          <h1>{t("cans.welcome", "打开 PDF，开始工作。")}</h1>
          <p>{t("cans.chooseOrDrop", "选择文件，或拖到这里。")}</p>
          <button
            className="cans-open"
            disabled={opening}
            onClick={() => picker.current?.click()}
          >
            <Icon name="folder-open" size={21} />
            {opening
              ? t("cans.opening", "正在打开…")
              : t("cans.open", "打开文件")}
            <kbd>Ctrl O</kbd>
          </button>
          <small>
            <Icon name="shield-check" size={16} />
            {t("cans.local", "文档在本机处理")}
          </small>
          {isDesktop && recentFiles.length > 0 && (
            <section
              className="cans-recent"
              aria-label={t("cans.recentFiles", "最近打开")}
            >
              <div className="cans-recent-title">
                {t("cans.recentFiles", "最近打开")}
              </div>
              <ul>
                {recentFiles.map((entry) => (
                  <li key={entry.path}>
                    <button
                      type="button"
                      className="cans-recent-item"
                      disabled={opening}
                      title={entry.path}
                      onClick={() => void openDiskPath(entry.path)}
                    >
                      <Icon name="file-text" size={13} />
                      <span className="cans-recent-name">{entry.name}</span>
                      <span className="cans-recent-path">{entry.path}</span>
                    </button>
                    <button
                      type="button"
                      className="cans-recent-remove"
                      aria-label={t("cans.removeRecent", "移除记录")}
                      onClick={() => setRecentFiles(removeRecentFile(entry.path))}
                    >
                      <Icon name="x" size={12} />
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          )}
        </main>
      ) : (
        <>
          <nav
            className="cans-tools"
            aria-label={t("cans.documentTools", "文档工具")}
          >
            <button
              aria-pressed={!selectedToolKey && workbench === "viewer"}
              disabled={modeWorkflow.switchingMode}
              onClick={() => changeView("viewer")}
            >
              <Icon name="book-open" size={18} />
              {t("cans.read", "阅读")}
            </button>
            <button
              aria-pressed={selectedToolKey === "pdfTextEditor"}
              disabled={modeWorkflow.switchingMode}
              onClick={() => {
                if (selectedToolKey !== "pdfTextEditor") {
                  void modeWorkflow.switchMode(() =>
                    handleToolSelect("pdfTextEditor"),
                  );
                }
              }}
            >
              <Icon name="file-pen" size={18} />
              {t("cans.edit", "编辑原文")}
            </button>
            <button
              aria-pressed={workbench === "pageEditor"}
              disabled={modeWorkflow.switchingMode}
              onClick={() => changeView("pageEditor")}
            >
              <Icon name="layers" size={18} />
              {t("cans.pages", "页面")}
            </button>
            <button
              aria-pressed={selectedToolKey === "sign"}
              disabled={modeWorkflow.switchingMode}
              onClick={() => {
                if (selectedToolKey === "sign") {
                  void modeWorkflow.switchMode(() =>
                    actions.setSelectedTool(null),
                  );
                } else {
                  void modeWorkflow.switchMode(() => handleToolSelect("sign"));
                }
              }}
            >
              <Icon name="signature" size={18} />
              {t("cans.sign", "电子签名")}
            </button>
            <span className="cans-tool-divider" />
            {selectedToolKey !== "pdfTextEditor" && (
              <button
                aria-label={t("cans.find", "查找文字")}
                onClick={() => viewer.searchInterfaceActions.open()}
              >
                <Icon name="search" size={18} />
              </button>
            )}
          </nav>
          <main className="cans-document-body">
            <div className="cans-document">
              <Workbench />
            </div>
            {selectedToolKey && (
              <aside className="cans-properties">
                <RightSidebar />
              </aside>
            )}
          </main>
        </>
      )}
      {notice && (
        <div className="cans-notice" role="status">
          {notice}
          <button
            aria-label={t("cans.dismiss", "关闭提示")}
            onClick={() => setNotice("")}
          >
            <Icon name="x" size={15} />
          </button>
        </div>
      )}
      {dragOver && (
        <div className="cans-drop" aria-hidden="true">
          {t("cans.drop", "松开以打开 PDF")}
        </div>
      )}
      {modeWorkflow.pendingCloseAction !== null && (
        <UnsavedChangesDialog
          opened
          saving={saving}
          title={t("cans.closeUnsaved.title", "文档尚未保存到本地")}
          body={t(
            "cans.closeUnsaved.body",
            "您对当前 PDF 的修改还未保存到本地文件。关闭前要先保存吗？",
          )}
          saveLabel={t("cans.closeUnsaved.saveAndClose", "保存并关闭")}
          keepWorkingLabel={t("cans.closeUnsaved.keepEditing", "继续编辑")}
          discardLabel={t(
            "cans.closeUnsaved.discardAndClose",
            "不保存直接关闭",
          )}
          onKeepWorking={modeWorkflow.clearPendingClose}
          onSave={async () => {
            const ok = await save();
            if (ok) modeWorkflow.finishCloseWithoutSave();
          }}
          onDiscard={modeWorkflow.finishCloseWithoutSave}
        />
      )}
      <NavigationWarningModal />
      {pluginsOpen && (
        <div
          className="cans-plugins-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label={t("cans.pluginsTitle", "插件管理")}
          onClick={(event) => {
            if (event.target === event.currentTarget) setPluginsOpen(false);
          }}
        >
          <div className="cans-plugins-modal">
            <div className="cans-plugins-head">
              <strong>{t("cans.pluginsTitle", "插件管理")}</strong>
              <div className="cans-plugins-head-actions">
                <button
                  type="button"
                  className="cans-plugins-install"
                  onClick={() => pluginPicker.current?.click()}
                >
                  {t("cans.installPlugin", "+ 安装插件 (.json)")}
                </button>
                <button
                  type="button"
                  aria-label={t("cans.close", "关闭")}
                  onClick={() => setPluginsOpen(false)}
                >
                  <Icon name="x" size={16} />
                </button>
              </div>
            </div>
            <div className="cans-plugins-list">
              {plugins.length === 0 ? (
                <p className="cans-plugins-empty">
                  {t(
                    "cans.pluginsEmpty",
                    "尚未安装插件。可点击右上角「安装插件 (.json)」，或将 CAN Translate 等配套插件清单放入 ~/.can-pdf/plugins/。",
                  )}
                </p>
              ) : (
                plugins.map((plugin) => (
                  <div key={plugin.id} className="cans-plugin-row">
                    <label className="cans-plugin-toggle">
                      <input
                        type="checkbox"
                        checked={plugin.enabled}
                        onChange={async (event) => {
                          try {
                            const next = await invokeTauri<CansPluginEntry[]>(
                              "set_plugin_enabled",
                              { id: plugin.id, enabled: event.currentTarget.checked },
                            );
                            setPlugins(next ?? []);
                          } catch (error) {
                            setNotice(String(error));
                          }
                        }}
                      />
                      <div>
                        <div className="cans-plugin-name">
                          <span>{plugin.name}</span>
                          {plugin.version && <small>v{plugin.version}</small>}
                          <small className="cans-plugin-tag">
                            {plugin.transport.type.toUpperCase()}
                          </small>
                        </div>
                        {plugin.description && (
                          <div className="cans-plugin-desc">{plugin.description}</div>
                        )}
                      </div>
                    </label>
                    <button
                      type="button"
                      className="cans-plugin-remove"
                      onClick={async () => {
                        try {
                          const next = await invokeTauri<CansPluginEntry[]>(
                            "uninstall_plugin",
                            { id: plugin.id },
                          );
                          setPlugins(next ?? []);
                        } catch (error) {
                          setNotice(String(error));
                        }
                      }}
                    >
                      {t("cans.uninstall", "卸载")}
                    </button>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
