import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import type { SubtitleRecord } from "@xakustudio/shared";
import { useAppStore } from "@/stores/appStore";
import { SubtitleStudioView } from "./SubtitleStudioView";

it("keeps an edited cue in the editor and preview when other cues refresh", async () => {
  const client = new QueryClient();
  const key = ["subtitles", "list", "drama"];
  const cue: SubtitleRecord = {
    id: "first", project_id: "drama", segment_id: null, start_ms: 0, end_ms: 1000,
    text: "First line", style_id: null, position_override_json: null,
  };
  client.setQueryData(key, [cue]);
  useAppStore.setState({ activeProjectId: "drama" });
  render(<QueryClientProvider client={client}><SubtitleStudioView /></QueryClientProvider>);
  const input = screen.getByLabelText("Cue 1 text");
  fireEvent.change(input, { target: { value: "Edited line" } });
  act(() => {
    client.setQueryData(key, [cue, { ...cue, id: "second", text: "Second line" }]);
  });
  await screen.findByLabelText("Cue 2 text");
  expect(input).toHaveValue("Edited line");
  expect(screen.getByText("Edited line")).toBeInTheDocument();
});
