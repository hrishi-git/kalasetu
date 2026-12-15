import { invoke as native } from "@tauri-apps/api/core";
import { get, writable } from "svelte/store";

type Event = { time: string; text: string; important: boolean };
export const events = writable<Event[]>([]);
export const recording = writable("");
export const verbose = writable(
  localStorage.getItem("kalasetu.verbose") === "true",
);
verbose.subscribe((value) =>
  localStorage.setItem("kalasetu.verbose", String(value)),
);
function preference(key: string) {
  const store = writable(localStorage.getItem(key) === "true");
  store.subscribe((v) => localStorage.setItem(key, String(v)));
  return store;
}
export const polling = preference("kalasetu.polling"),
  notifications = preference("kalasetu.notifications");
export function notify(event: string) {
  if (get(notifications))
    void native("desktop_notice", { event }).catch(() =>
      report("Desktop notification unavailable", true),
    );
}
let pending = Promise.resolve();
export function report(text: string, important = false) {
  const now = new Date();
  events.update((rows) => [
    ...rows.slice(-399),
    { time: now.toLocaleTimeString(), text, important },
  ]);
  if (get(recording)) {
    const line =
      now.toISOString() + " " + (important ? "INFO " : "DETAIL ") + text;
    pending = pending
      .then(() => native<void>("record_event", { line }))
      .catch(() => {
        recording.set("");
        report("Log recording stopped. Check the destination.", true);
      });
  }
}
export async function toggleLog() {
  if (get(recording)) {
    report("Recording stopped", true);
    recording.set("");
    await pending;
    await native("stop_log");
  } else {
    const path = await native<string | null>("start_log");
    if (path) {
      recording.set(path);
      report("Recording started", true);
    }
  }
}
// Keep arguments, return values, URLs and raw errors out of both outputs.
const labels: Record<string, string> = {
  editor_targets: "Find creative projects",
  choose_editor: "Configure creative app",
  launch_editor: "Open creative app",
  library: "Asset library",
  open_drop: "Open dropped project",
  choose: "Open folder",
  reopen: "Open project",
  refresh: "Read local changes",
  sync_status: "Read team status",
  join: "Download project",
  prepare: "Review changes",
  confirm: "Apply changes",
  reservation: "File reservation",
  workspace_edit: "Edit workspace",
  branch_action: "Change branches",
  browse: "List server projects",
  automatic: "Change automatic reservations",
  resolve: "Combine versions",
  backup_copy: "Recover a copy",
  restore: "Save a copy",
  recover_version: "Restore working version",
  file_versions: "Read file history",
  team_versions: "Read team activity",
  disconnect: "Forget account",
  forget: "Forget recent project",
};
const actions: Record<string, string> = {
  save: "Save version",
  share: "Upload versions",
  update: "Pull updates",
  discard: "Undo changes",
  lfs: "Configure large files",
  attach: "Add workspace shortcut",
  remove: "Remove workspace shortcut",
  create: "Create",
  delete: "Remove",
  configure: "Set workspace server",
  switch: "Switch branch",
  merge: "Merge branch",
  end: "End branch",
  lock: "Reserve file",
  unlock: "Release file",
};
export const invoke: typeof native = async <T>(
  cmd: string,
  args?: Parameters<typeof native>[1],
  options?: Parameters<typeof native>[2],
) => {
  const data = args as
    | {
        action?: string;
        request?: { action: string };
        change?: { action: string };
        operation?: string;
        fresh?: boolean;
      }
    | undefined;
  const code =
    data?.request?.action ??
    data?.change?.action ??
    data?.action ??
    data?.operation ??
    "";
  const label =
    cmd === "sync_status" && data?.fresh
      ? "Check for updates"
      : (labels[cmd] ?? cmd.replaceAll("_", " ")) +
        (Object.hasOwn(actions, code) ? " · " + actions[code] : "");
  const important =
    (!!labels[cmd] && !["refresh", "sync_status", "prepare"].includes(cmd)) ||
    !!data?.fresh;
  report(label + " — started");
  try {
    const value = await native<T>(cmd, args, options);
    if (cmd === "join" && value) notify("join");
    if (cmd === "confirm" && ["share", "update"].includes(code)) notify(code);
    if (cmd === "reservation" && ["lock", "unlock"].includes(code))
      notify("reservation");
    if (cmd === "sync_status" && data?.fresh) {
      const status = value as {
        online: boolean;
        incoming: number | null;
        outgoing: number | null;
      };
      report(
        !status.online
          ? "Server check unavailable"
          : status.incoming === null || status.outgoing === null
            ? "Server checked · comparison unavailable"
            : `Server checked · ${status.incoming} to download · ${status.outgoing} to upload`,
        true,
      );
      return value;
    }
    report(
      label +
        ((value === null && ["join", "choose"].includes(cmd)) || value === false
          ? " — cancelled"
          : " — finished"),
      important,
    );
    return value;
  } catch (error) {
    report(
      label + " — failed",
      !["side_image", "preview", "version_image"].includes(cmd),
    );
    throw error;
  }
};
