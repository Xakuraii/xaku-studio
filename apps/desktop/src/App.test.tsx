import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import App from "@/App";
import { useAppStore } from "@/stores/appStore";

describe("XakuStudio workstation shell", () => {
  beforeEach(() => {
    useAppStore.setState({
      activeSection: "home",
      activeProjectId: null,
      theme: "dark",
      latestProgress: null,
    });
  });

  it("renders workstation dashboard, navigates across Stage 6 views, and switches themes", async () => {
    render(<App />);

    expect(
      screen.getByText(
        (_, node) =>
          node?.tagName === "DIV" && node?.textContent === "XakuStudio"
      )
    ).toBeInTheDocument();
    expect(screen.getByText("Dubbing workspace")).toBeInTheDocument();
    expect(screen.getByText("FFmpeg Engine")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^Auto-Dubbing$/i }));
    expect(await screen.findByText("Auto-dubbing studio")).toBeInTheDocument();
    expect(
      screen.getByText("Dubbing setup")
    ).toBeInTheDocument();

    fireEvent.click(
      screen.getByRole("button", { name: /Translation & Glossary/i })
    );
    expect(screen.getByText(/Context & Glossary/i)).toBeInTheDocument();

    fireEvent.click(
      screen.getByRole("button", { name: /Characters & Voices/i })
    );
    expect(await screen.findByText("Voice Audition Sample")).toBeInTheDocument();
    expect(screen.getByText(/Character Voice Profiles/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^Manual Studio$/i }));
    expect(
      await screen.findByRole("heading", { name: "Manual Studio & Timeline" })
    ).toBeInTheDocument();
    expect(screen.getByText("Audio Mix & Ducking")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^Subtitle Studio$/i }));
    expect(
      await screen.findByRole("heading", { name: "Subtitle Studio" })
    ).toBeInTheDocument();
    expect(screen.getByText("Khmer Style Settings")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Export & QA/i }));
    expect(
      await screen.findByRole("heading", { name: /Video Export & QA/i })
    ).toBeInTheDocument();
    expect(screen.getByText("Render Configuration")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^Projects$/i }));
    expect(
      await screen.findByText("New Project", undefined, { timeout: 5000 })
    ).toBeInTheDocument();

    fireEvent.click(
      screen.getByRole("button", { name: /Models & Providers/i })
    );
    expect(
      await screen.findByText("Models, Providers & Task Queue")
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Settings/i }));
    expect(await screen.findByText("Appearance")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Light" }));
    expect(document.documentElement.classList.contains("dark")).toBe(false);
  });
});
