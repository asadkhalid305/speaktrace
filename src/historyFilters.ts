export type HistoryFilterEntry = { recorded_at: string; text: string };
export type HistoryPeriod = "all" | "today" | "week";

// Compare local calendar days so the filter matches the dates shown in History.
export function filterHistory<T extends HistoryFilterEntry>(entries: T[], query: string, period: HistoryPeriod, now = new Date()): T[] {
  const term = query.trim().toLocaleLowerCase();
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  if (period === "week") start.setDate(start.getDate() - 6);
  return entries.filter((entry) => {
    if (!entry.text.toLocaleLowerCase().includes(term)) return false;
    if (period === "all") return true;
    const date = new Date(entry.recorded_at);
    if (Number.isNaN(date.getTime())) return false;
    const entryDay = new Date(date.getFullYear(), date.getMonth(), date.getDate());
    const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
    return entryDay >= start && entryDay <= today;
  });
}
