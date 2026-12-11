import { create } from "zustand";
import type { TaskProgressEvent } from "@xakustudio/shared";

export type NavSection =
  | "home"
  | "projects"
  | "auto-dubbing"
  | "manual-studio"
  | "characters"
  | "subtitles"
  | "batch"
  | "export"
  | "models"
  | "settings";

export type ThemeMode = "dark" | "light";

export interface ToastItem {
  id: string;
  tone: "info" | "success" | "warning" | "error";
  title: string;
  message?: string;
}

export interface JumpTarget {
  segmentId?: string | null;
  subtitleId?: string | null;
}

interface AppStoreState {
  activeSection: NavSection;
  activeProjectId: string | null;
  theme: ThemeMode;
  latestProgress: TaskProgressEvent | null;
  toasts: ToastItem[];
  jumpTarget: JumpTarget | null;
  shortcutsOpen: boolean;
  setActiveSection: (section: NavSection) => void;
  setActiveProjectId: (projectId: string | null) => void;
  toggleTheme: () => void;
  setTheme: (theme: ThemeMode) => void;
  setLatestProgress: (progress: TaskProgressEvent | null) => void;
  pushToast: (toast: Omit<ToastItem, "id">) => void;
  dismissToast: (id: string) => void;
  jumpToSegmentOrSubtitle: (section: NavSection, target: JumpTarget) => void;
  clearJumpTarget: () => void;
  setShortcutsOpen: (open: boolean) => void;
}

export const useAppStore = create<AppStoreState>((set) => ({
  activeSection: "home",
  activeProjectId: null,
  theme: "dark",
  latestProgress: null,
  toasts: [],
  jumpTarget: null,
  shortcutsOpen: false,
  setActiveSection: (activeSection) => set({ activeSection }),
  setActiveProjectId: (activeProjectId) => set({ activeProjectId }),
  toggleTheme: () =>
    set((state) => ({ theme: state.theme === "dark" ? "light" : "dark" })),
  setTheme: (theme) => set({ theme }),
  setLatestProgress: (latestProgress) => set({ latestProgress }),
  pushToast: (toast) => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    set((state) => ({
      toasts: [...state.toasts.slice(-4), { ...toast, id }],
    }));
    setTimeout(() => {
      set((state) => ({
        toasts: state.toasts.filter((t) => t.id !== id),
      }));
    }, 4500);
  },
  dismissToast: (id) =>
    set((state) => ({
      toasts: state.toasts.filter((t) => t.id !== id),
    })),
  jumpToSegmentOrSubtitle: (activeSection, jumpTarget) =>
    set({ activeSection, jumpTarget }),
  clearJumpTarget: () => set({ jumpTarget: null }),
  setShortcutsOpen: (shortcutsOpen) => set({ shortcutsOpen }),
}));
