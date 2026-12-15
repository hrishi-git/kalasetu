export type Entry = {
  path: string;
  status: string;
  staged?: boolean;
  from?: string | null;
  modified?: number;
  size?: number | null;
  id?: string;
};
export const basename = (p: string) => p.slice(p.lastIndexOf("/") + 1);
export const directory = (p: string) => p.slice(0, p.lastIndexOf("/") + 1);
export const extension = (p: string) => {
  const name = basename(p);
  const dot = name.lastIndexOf(".");
  return dot > 0 && dot < name.length - 1
    ? name.slice(dot + 1).toLowerCase()
    : "";
};
export function bytes(n?: number | null) {
  if (n == null) return "—";
  const i = Math.min(4, Math.floor(Math.log(Math.max(1, n)) / Math.log(1024)));
  return (
    (n / 1024 ** i).toLocaleString(undefined, {
      maximumFractionDigits: i ? 1 : 0,
    }) +
    " " +
    ["B", "KB", "MB", "GB", "TB"][i]
  );
}
const dt = new Intl.DateTimeFormat(undefined, {
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});
export const timestamp = (us?: number) =>
  us == null ? "—" : dt.format(new Date(us / 1000));
export const canRevert = (f: Entry) =>
  !f.staged && ["Modified", "Deleted"].includes(f.status);
const collator = new Intl.Collator(undefined, {
  numeric: true,
  sensitivity: "base",
});
export function folderSort(
  files: Entry[],
  type: string,
  sort: "name" | "size" | "modified",
  desc: boolean,
) {
  const groups = new Map<string, Entry[]>();
  for (const f of files) {
    if (type !== "*" && extension(f.path) !== type) continue;
    const dir = directory(f.path);
    if (!groups.has(dir)) groups.set(dir, []);
    groups.get(dir)!.push(f);
  }
  return [...groups.keys()].sort(collator.compare).flatMap((dir) =>
    groups.get(dir)!.sort((a, b) => {
      const name = collator.compare(basename(a.path), basename(b.path));
      if (sort === "name") return desc ? -name : name;
      const x = a[sort],
        y = b[sort];
      if (x == null || y == null) return x == y ? name : x == null ? 1 : -1;
      return (desc ? y - x : x - y) || name;
    }),
  );
}
export function isPinned(path: string, pins: Set<string>) {
  if (pins.has(path)) return true;
  for (let i = path.indexOf("/"); i !== -1; i = path.indexOf("/", i + 1)) {
    if (pins.has(path.slice(0, i + 1))) return true;
  }
  return false;
}
export function companions(changes: Entry[], selected: Set<string>) {
  const missing = new Set<string>();
  for (const { path } of changes) {
    if (!/\.(meta|uid)$/i.test(path)) continue;
    const base = path.slice(0, path.lastIndexOf("."));
    if (selected.has(base) && !selected.has(path)) missing.add(path);
  }
  return [...missing];
}
