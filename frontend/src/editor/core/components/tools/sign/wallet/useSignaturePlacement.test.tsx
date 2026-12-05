import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import { useSignaturePlacement } from "@editor/components/tools/sign/wallet/useSignaturePlacement";
import type { WalletEntry } from "@editor/components/tools/sign/wallet/walletEntry";

let mockIsPlacementMode = false;

vi.mock("@editor/contexts/SignatureContext", () => ({
  useSignature: () => ({
    isPlacementMode: mockIsPlacementMode,
    isApplyingSignatures: false,
    isSignatureApiReady: true,
  }),
}));

vi.mock("@editor/contexts/ViewerContext", () => ({
  useViewer: () => ({
    activeFileIndex: 0,
  }),
}));

const sampleEntry: WalletEntry = {
  key: "sig-img-1",
  label: "Image signature",
  dataUrl: "data:image/png;base64,AAA",
  type: "image",
};

describe("useSignaturePlacement", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    mockIsPlacementMode = false;
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("cancels retry timers once placement mode becomes active so stamping once does not re-arm placement", () => {
    const onActivate = vi.fn(() => {
      mockIsPlacementMode = true;
    });
    const onDeactivate = vi.fn();
    const onParameterChange = vi.fn();

    const { result, rerender } = renderHook(() =>
      useSignaturePlacement({
        onParameterChange,
        onActivate,
        onDeactivate,
      }),
    );

    act(() => {
      result.current.arm(sampleEntry);
    });

    // Attempt 0 activates at PLACEMENT_ACTIVATION_DELAY (50ms).
    act(() => {
      vi.advanceTimersByTime(60);
    });
    expect(onActivate).toHaveBeenCalledTimes(1);

    // Sync React state with placement mode becoming active, which should cancel 600ms/1500ms retries.
    rerender();
    expect(result.current.placingKey).toBe(sampleEntry.key);

    // Simulate a single stamp being placed before 600ms: placement mode exits.
    act(() => {
      vi.advanceTimersByTime(140);
      mockIsPlacementMode = false;
      rerender();
    });
    expect(result.current.placingKey).toBeNull();

    // Advance past all retry delays (600ms, 1500ms): onActivate must never re-fire.
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(onActivate).toHaveBeenCalledTimes(1);
    expect(result.current.placingKey).toBeNull();
  });
});
