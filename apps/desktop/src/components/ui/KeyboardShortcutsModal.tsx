import { Keyboard, X } from "lucide-react";
import { useAppStore } from "@/stores/appStore";

const SHORTCUTS = [
  { keys: "Ctrl + Z", action: "Undo last timeline / edit operation" },
  { keys: "Ctrl + Shift + Z", action: "Redo undone operation" },
  { keys: "Ctrl + S", action: "Save project snapshot" },
  { keys: "Space", action: "Play / pause video preview (outside text fields)" },
  { keys: "Left / Right", action: "Seek preview video -/+ 1 second (outside text fields)" },
  { keys: "?", action: "Toggle Keyboard Shortcuts reference" },
];

export function KeyboardShortcutsModal() {
  const open = useAppStore((s) => s.shortcutsOpen);
  const setOpen = useAppStore((s) => s.setShortcutsOpen);
  if (!open) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
    >
      <div className="w-full max-w-md rounded-xl border border-border bg-surface p-5 shadow-2xl">
        <div className="flex items-center justify-between border-b border-border pb-3">
          <div className="flex items-center gap-2 text-sm font-semibold">
            <Keyboard className="h-4 w-4 text-primary" />
            Keyboard Shortcuts
          </div>
          <button
            type="button"
            onClick={() => setOpen(false)}
            className="rounded p-1 text-muted-foreground hover:text-foreground cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
        <div className="mt-4 space-y-2.5 text-xs">
          {SHORTCUTS.map((s) => (
            <div key={s.keys} className="flex items-center justify-between gap-4">
              <span className="text-muted-foreground">{s.action}</span>
              <kbd className="rounded border border-border bg-surface-elevated px-2 py-0.5 font-mono text-[11px] font-semibold">
                {s.keys}
              </kbd>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
