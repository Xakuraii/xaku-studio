import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { VirtualList } from "@/components/ui/VirtualList";
import { BatchProcessingView } from "@/features/batch/BatchProcessingView";
import { SettingsView } from "@/features/settings/SettingsView";
import { useHistoryStore } from "@/stores/historyStore";

describe("workstation UI & state utilities", () => {
  it("virtualizes large item lists beyond 40 rows", () => {
    const items = Array.from({ length: 500 }, (_, i) => i);
    render(
      <VirtualList
        items={items}
        itemHeight={40}
        containerHeight={200}
        getKey={(n) => String(n)}
        renderItem={(n) => <div>Line {n}</div>}
      />
    );
    expect(screen.getByText("Line 0")).toBeInTheDocument();
    expect(screen.queryByText("Line 499")).not.toBeInTheDocument();
  });

  it("supports undo and redo history commands cleanly", async () => {
    useHistoryStore.getState().clear();
    let count = 0;
    useHistoryStore.getState().push({
      label: "Increment",
      undo: () => {
        count -= 1;
      },
      redo: () => {
        count += 1;
      },
    });
    count = 1;
    await act(async () => {
      await useHistoryStore.getState().undo();
    });
    expect(count).toBe(0);
    await act(async () => {
      await useHistoryStore.getState().redo();
    });
    expect(count).toBe(1);
  });

  it("renders confirmation dialog actions", () => {
    const onConfirm = vi.fn();
    const onCancel = vi.fn();
    render(
      <ConfirmDialog
        open
        title="Delete Backup?"
        description="Removes the backup archive."
        confirmLabel="Remove"
        onConfirm={onConfirm}
        onCancel={onCancel}
      />
    );
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onConfirm).toHaveBeenCalledOnce();
    expect(onCancel).toHaveBeenCalledOnce();
  });

  it("renders BatchProcessingView and SettingsView without runtime crash outside Tauri", () => {
    const client = new QueryClient();
    render(
      <QueryClientProvider client={client}>
        <BatchProcessingView />
        <SettingsView />
      </QueryClientProvider>
    );
    expect(screen.getByText("Batch Episode Localization")).toBeInTheDocument();
    expect(screen.getByText("Appearance")).toBeInTheDocument();
  });
});
