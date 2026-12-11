import { create } from "zustand";

export interface HistoryCommand {
  label: string;
  undo: () => Promise<void> | void;
  redo: () => Promise<void> | void;
}

interface HistoryStoreState {
  past: HistoryCommand[];
  future: HistoryCommand[];
  busy: boolean;
  push: (cmd: HistoryCommand) => void;
  undo: () => Promise<string | null>;
  redo: () => Promise<string | null>;
  clear: () => void;
}

export const useHistoryStore = create<HistoryStoreState>((set, get) => ({
  past: [],
  future: [],
  busy: false,
  push: (cmd) =>
    set((s) => ({
      past: [...s.past.slice(-49), cmd],
      future: [],
    })),
  undo: async () => {
    const { past, busy } = get();
    if (busy || past.length === 0) return null;
    const target = past[past.length - 1];
    set({ busy: true });
    try {
      await target.undo();
      set((s) => ({
        past: s.past.slice(0, -1),
        future: [target, ...s.future.slice(0, 49)],
        busy: false,
      }));
      return target.label;
    } catch {
      set({ busy: false });
      return null;
    }
  },
  redo: async () => {
    const { future, busy } = get();
    if (busy || future.length === 0) return null;
    const target = future[0];
    set({ busy: true });
    try {
      await target.redo();
      set((s) => ({
        past: [...s.past.slice(-49), target],
        future: s.future.slice(1),
        busy: false,
      }));
      return target.label;
    } catch {
      set({ busy: false });
      return null;
    }
  },
  clear: () => set({ past: [], future: [], busy: false }),
}));
