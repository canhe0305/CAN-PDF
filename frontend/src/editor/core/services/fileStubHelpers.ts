import { StirlingFile, StirlingFileStub } from "@editor/types/fileContext";
import {
  createChildStub,
  generateProcessedFileMetadata,
} from "@editor/contexts/file/fileActions";
import { createStirlingFile } from "@editor/types/fileContext";
import { ToolId } from "@editor/types/toolId";

/**
 * Create StirlingFiles and StirlingFileStubs from exported files
 * Used when saving page editor changes to create version history
 */
export interface CreateStirlingFilesOptions {
  /** Reuse parent's page metadata/thumbnail when an edit keeps page count and layout intact. */
  reuseParentMetadata?: boolean;
}

export async function createStirlingFilesAndStubs(
  files: File[],
  parentStub: StirlingFileStub,
  toolId: ToolId,
  /** Shown instead of the tool's name in version history (a policy passes its pipeline name). */
  label?: string,
  options?: CreateStirlingFilesOptions,
): Promise<{ stirlingFiles: StirlingFile[]; stubs: StirlingFileStub[] }> {
  const stirlingFiles: StirlingFile[] = [];
  const stubs: StirlingFileStub[] = [];

  for (const file of files) {
    const processedFileMetadata = options?.reuseParentMetadata
      ? parentStub.processedFile
      : await generateProcessedFileMetadata(file);
    const thumbnailUrl = options?.reuseParentMetadata
      ? (parentStub.processedFile?.thumbnailUrl ?? parentStub.thumbnailUrl)
      : processedFileMetadata?.thumbnailUrl;
    const childStub = createChildStub(
      parentStub,
      { toolId, timestamp: Date.now(), ...(label ? { label } : {}) },
      file,
      thumbnailUrl,
      processedFileMetadata,
    );

    const stirlingFile = createStirlingFile(file, childStub.id);
    stirlingFiles.push(stirlingFile);
    stubs.push(childStub);
  }

  return { stirlingFiles, stubs };
}
