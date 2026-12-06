import { listen } from "@tauri-apps/api/event";

export interface RecentPdfEntry {
  path: string;
  name: string;
  openedAt: number;
}

const RECENT_FILES_KEY = "cans:recent-files:v1";
const MAX_RECENT_FILES = 8;

type TauriBridge = {
  invoke: (
    cmd: string,
    args?: unknown,
    options?: Record<string, unknown>,
  ) => Promise<unknown>;
};

function getTauriBridge(): TauriBridge | null {
  if (typeof window === "undefined") return null;
  const bridge = (window as unknown as { __TAURI_INTERNALS__?: TauriBridge })
    .__TAURI_INTERNALS__;
  if (!bridge || typeof bridge.invoke !== "function") return null;
  return bridge;
}

export function isTauriDesktop(): boolean {
  return getTauriBridge() !== null;
}

export function invokeTauri(
  cmd: string,
  args?: Record<string, unknown>,
): Promise<unknown> {
  const bridge = getTauriBridge();
  if (!bridge) return Promise.resolve(undefined);
  return bridge.invoke(cmd, args);
}

/**
 * Pack metadata JSON and binary payload into the framing expected by
 * `src-tauri/src/binary.rs::unpack`: 4-byte LE metadata length + JSON + bytes.
 */
export function packBinaryPacket(
  meta: Record<string, unknown>,
  payload: Uint8Array,
): Uint8Array {
  const metaBytes = new TextEncoder().encode(JSON.stringify(meta));
  const packet = new Uint8Array(4 + metaBytes.length + payload.length);
  new DataView(packet.buffer).setUint32(0, metaBytes.length, true);
  packet.set(metaBytes, 4);
  packet.set(payload, 4 + metaBytes.length);
  return packet;
}

function toUint8Array(data: unknown): Uint8Array<ArrayBuffer> | null {
  if (data instanceof ArrayBuffer) {
    return data.byteLength > 0 ? new Uint8Array(data) : null;
  }
  if (ArrayBuffer.isView(data)) {
    if (data.byteLength === 0) return null;
    if (data.buffer instanceof ArrayBuffer) {
      return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
    }
    const copy = new Uint8Array(data.byteLength);
    copy.set(new Uint8Array(data.buffer, data.byteOffset, data.byteLength));
    return copy;
  }
  if (Array.isArray(data) && data.length > 0) {
    return new Uint8Array(data as number[]);
  }
  return null;
}

export function fileNameFromPath(path: string): string {
  const parts = path.split(/[/\\]/);
  return parts[parts.length - 1] || "document.pdf";
}

export async function readLocalPdfFile(path: string): Promise<File> {
  const bridge = getTauriBridge();
  if (!bridge) {
    throw new Error("当前环境不支持直接读取本地路径。");
  }
  const raw = await bridge.invoke("read_local_pdf", { path });
  const bytes = toUint8Array(raw);
  if (!bytes) {
    throw new Error("读取本地 PDF 失败：文件为空或格式无效。");
  }
  return new File([bytes], fileNameFromPath(path), {
    type: "application/pdf",
  });
}

export async function writeLocalPdfAtomic(
  path: string,
  blob: Blob,
): Promise<void> {
  const bridge = getTauriBridge();
  if (!bridge) {
    throw new Error("当前环境不支持原生覆盖保存。");
  }
  const payload = new Uint8Array(await blob.arrayBuffer());
  const packet = packBinaryPacket({ path }, payload);
  await bridge.invoke("write_local_pdf", packet);
}

export async function getLaunchPdfPath(): Promise<string | null> {
  const result = await invokeTauri("get_launch_file");
  return typeof result === "string" && result.trim().length > 0
    ? result
    : null;
}

function normalizeOpenPaths(raw: unknown): string[] {
  if (typeof raw === "string") {
    const trimmed = raw.trim();
    return trimmed.length > 0 ? [trimmed] : [];
  }
  if (!Array.isArray(raw)) return [];
  const seen = new Set<string>();
  const paths: string[] = [];
  for (const item of raw) {
    if (typeof item !== "string") continue;
    const trimmed = item.trim();
    if (trimmed.length > 0 && !seen.has(trimmed)) {
      seen.add(trimmed);
      paths.push(trimmed);
    }
  }
  return paths;
}

export async function takePendingOpenPdfPaths(): Promise<string[]> {
  const result = await invokeTauri("take_pending_open_files");
  return normalizeOpenPaths(result);
}

export async function subscribeOpenPdfEvents(
  onPaths: (paths: string[]) => void,
): Promise<() => void> {
  if (!isTauriDesktop()) return () => {};
  const unlisten = await listen<string[] | string>("cans:open-file", (event) => {
    const paths = normalizeOpenPaths(event.payload);
    if (paths.length > 0) {
      onPaths(paths);
    }
  });
  return () => {
    void unlisten();
  };
}

export function loadRecentFiles(): RecentPdfEntry[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(RECENT_FILES_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (item): item is RecentPdfEntry =>
          Boolean(item) &&
          typeof item.path === "string" &&
          item.path.length > 0 &&
          typeof item.name === "string" &&
          typeof item.openedAt === "number",
      )
      .slice(0, MAX_RECENT_FILES);
  } catch {
    return [];
  }
}

export function recordRecentFile(path: string, name?: string): RecentPdfEntry[] {
  const next: RecentPdfEntry[] = [
    {
      path,
      name: name || fileNameFromPath(path),
      openedAt: Date.now(),
    },
    ...loadRecentFiles().filter((entry) => entry.path !== path),
  ].slice(0, MAX_RECENT_FILES);
  try {
    window.localStorage.setItem(RECENT_FILES_KEY, JSON.stringify(next));
  } catch {
    /* ignore storage quota failures */
  }
  return next;
}

export function removeRecentFile(path: string): RecentPdfEntry[] {
  const next = loadRecentFiles().filter((entry) => entry.path !== path);
  try {
    window.localStorage.setItem(RECENT_FILES_KEY, JSON.stringify(next));
  } catch {
    /* ignore storage quota failures */
  }
  return next;
}

export interface SystemOcrStatus {
  engine: string;
  languages: string[];
  maxDimension: number;
}

export interface SystemOcrLine {
  text: string;
  confidence: number | null;
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

export interface MmapPdfInfo {
  docId: string;
  fileName: string;
  byteLength: number;
  url: string;
}

export async function getSystemOcrStatus(): Promise<SystemOcrStatus | null> {
  if (!isTauriDesktop()) return null;
  try {
    const res = await invokeTauri("system_ocr_status");
    if (!res || typeof res !== "object") return null;
    return res as SystemOcrStatus;
  } catch {
    return null;
  }
}

export async function recognizeSystemOcr(
  width: number,
  height: number,
  language: string,
  rgba: Uint8ClampedArray,
): Promise<SystemOcrLine[]> {
  const bridge = getTauriBridge();
  if (!bridge) {
    throw new Error("当前环境不支持系统原生 OCR。");
  }
  const bytes = new Uint8Array(rgba.buffer, rgba.byteOffset, rgba.byteLength);
  const packet = packBinaryPacket({ width, height, language }, bytes);
  const res = await bridge.invoke("system_ocr_recognize", packet);
  return Array.isArray(res) ? (res as SystemOcrLine[]) : [];
}

export async function subsetFontInRust(
  fontBytes: Uint8Array,
  text: string,
): Promise<Uint8Array | null> {
  const bridge = getTauriBridge();
  if (!bridge) return null;
  try {
    const packet = packBinaryPacket({ text }, fontBytes);
    const res = await bridge.invoke("subset_font", packet);
    return toUint8Array(res);
  } catch {
    return null;
  }
}

export async function openMmapPdf(path: string): Promise<MmapPdfInfo | null> {
  const bridge = getTauriBridge();
  if (!bridge) return null;
  const res = await bridge.invoke("open_mmap_pdf", { path });
  return res && typeof res === "object" ? (res as MmapPdfInfo) : null;
}

export async function closeMmapPdf(docId: string): Promise<void> {
  await invokeTauri("close_mmap_pdf", { docId });
}
