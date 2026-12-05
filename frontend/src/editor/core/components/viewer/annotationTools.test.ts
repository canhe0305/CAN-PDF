import { describe, expect, it } from "vitest";
import type { AnnotationTool } from "@embedpdf/plugin-annotation";
import { PdfAnnotationSubtype, type PdfAnnotationObject } from "@embedpdf/models";
import { registerAnnotationTools } from "@editor/components/viewer/annotationTools";

describe("registerAnnotationTools", () => {
  it("patches an existing built-in stamp tool to deactivate after create and select the placed stamp", () => {
    const tools = new Map<string, AnnotationTool>();
    const pointerHandler = { create: () => ({}) };
    tools.set("stamp", {
      id: "stamp",
      name: "Image",
      matchScore: (a: PdfAnnotationObject) =>
        a.type === PdfAnnotationSubtype.STAMP ? 1 : 0,
      interaction: { exclusive: false, cursor: "copy" },
      defaults: { type: PdfAnnotationSubtype.STAMP },
      behavior: { insertUpright: true, useAppearanceStream: false },
      pointerHandler,
    } as unknown as AnnotationTool);

    const api = {
      getTool: (id: string) => tools.get(id),
      addTool: (tool: AnnotationTool) => {
        tools.set(tool.id, tool);
      },
    };

    registerAnnotationTools(api);

    const patchedStamp = tools.get("stamp");
    expect(patchedStamp).toBeDefined();
    expect(patchedStamp?.behavior).toMatchObject({
      insertUpright: true,
      useAppearanceStream: false,
      deactivateToolAfterCreate: true,
      selectAfterCreate: true,
    });
    expect(patchedStamp?.pointerHandler).toBe(pointerHandler);
  });

  it("registers a single-shot stamp tool when none is pre-registered", () => {
    const tools = new Map<string, AnnotationTool>();

    const api = {
      getTool: (id: string) => tools.get(id),
      addTool: (tool: AnnotationTool) => {
        tools.set(tool.id, tool);
      },
    };

    registerAnnotationTools(api);

    const stamp = tools.get("stamp");
    expect(stamp?.behavior).toMatchObject({
      deactivateToolAfterCreate: true,
      selectAfterCreate: true,
    });
  });
});
