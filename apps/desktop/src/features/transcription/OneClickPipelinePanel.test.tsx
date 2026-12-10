import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { getAutoDubStatus, startAutoDubPipeline } from "@/lib/tauri";
import { OneClickPipelinePanel } from "./OneClickPipelinePanel";

vi.mock("@/lib/tauri", () => ({
  isTauriRuntime: () => true,
  getAutoDubStatus: vi.fn(),
  startAutoDubPipeline: vi.fn(),
  cancelAutoDubPipeline: vi.fn(),
  resumeAutoDubPipeline: vi.fn(),
}));

const idle = {
  project_id: "drama", pipeline_run_id: null, overall_status: "idle", overall_progress: 0,
  completed_steps: 0, total_steps: 0, can_resume: false, tasks: [],
  latest_export_id: null, latest_export_status: null,
};

function renderSetup(translated: number, onReview = vi.fn()) {
  vi.mocked(getAutoDubStatus).mockResolvedValue(idle);
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <OneClickPipelinePanel projectId="drama" hfMissing geminiMissing hasAudio
        translated={translated} totalLines={2} projectBusy={false} onReview={onReview} />
    </QueryClientProvider>
  );
}

describe("auto-dubbing setup", () => {
  it("starts from complete translations without a translation key or diarization", async () => {
    vi.mocked(startAutoDubPipeline).mockResolvedValue({ ...idle, total_steps: 4 });
    renderSetup(2);
    expect(screen.getByRole("button", { name: "Start auto-dubbing" })).toBeDisabled();
    fireEvent.click(screen.getByRole("radio", { name: /Saved translations/ }));
    fireEvent.click(screen.getByRole("button", { name: "Dub saved translations" }));
    await waitFor(() => expect(startAutoDubPipeline).toHaveBeenCalledWith("drama",
      expect.objectContaining({ use_saved_translations: true, include_diarization: false })));
    expect(await screen.findByText("Started dubbing with 4 steps.")).toBeInTheDocument();
  });

  it("routes an incomplete script back to translation review", () => {
    const review = vi.fn();
    renderSetup(1, review);
    fireEvent.click(screen.getByRole("radio", { name: /Saved translations/ }));
    expect(screen.getByRole("button", { name: "Dub saved translations" })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "Review translations (1/2)" }));
    expect(review).toHaveBeenCalledOnce();
  });
});
