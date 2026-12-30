import { type Lang, type Strings, locale } from "../i18n";
import type { DatePrecision, Item, Reason } from "../types/item";

/** Parses YYYY-MM-DD as a local date (not UTC, which can shift the day). */
export function parseDate(value: string): Date {
  const [y, m, d] = value.split("-").map(Number);
  const date = new Date(2000, 0, 1);
  date.setFullYear(y, m - 1, d);
  return date;
}

export function formatDate(value: string, precision: DatePrecision | null, lang: Lang): string {
  const options: Intl.DateTimeFormatOptions = { year: "numeric" };
  if (precision !== "year") options.month = "long";
  if (precision === null || precision === "day") options.day = "numeric";
  return new Intl.DateTimeFormat(locale(lang), options).format(parseDate(value));
}

export const itemDate = (item: Item, lang: Lang) =>
  formatDate(item.timeline_date, item.event_precision, lang);

/** Markdown markers are not shown in one-line previews. */
export const plain = (text: string) =>
  text
    .replace(/^[ \t]*(#{1,6}[ \t]+|>[ \t]?|([-*+]|\d+\.)[ \t]+(\[[ xX]\][ \t]+)?|```.*$)/gm, "")
    .replace(/(\*\*|__|~~|`)(.+?)\1/g, "$2")
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1");

/** The title, or the first line of the text for untitled quick entries. */
export function heading(item: Item, t: Strings): string {
  const firstLine = plain(item.body).trim().split("\n")[0] ?? "";
  const chars = Array.from(firstLine);
  const short = chars.length > 70 ? `${chars.slice(0, 70).join("")}…` : firstLine;
  return item.title.trim() || short || t.untitled;
}

export function excerpt(item: Item, max = 160): string {
  const lines = plain(item.body).trim().split("\n");
  const text = (item.title.trim() ? lines : lines.slice(1)).join(" ").trim();
  const chars = Array.from(text);
  return chars.length > max ? `${chars.slice(0, max).join("")}…` : text;
}

export function reasonText(reason: Reason, t: Strings, lang: Lang): string {
  const list = (values: string[]) => values.join(lang === "ar" ? "، " : ", ");
  switch (reason.type) {
    case "on_this_day":
    case "added_on_this_day":
      return (
        (reason.type === "on_this_day" ? t.writtenAgo : t.memory.addedAgo) +
        new Intl.RelativeTimeFormat(locale(lang), { numeric: "always" }).format(-reason.years, "year")
      );
    case "linked":
      return `${t.memory.linked}: ${reason.count}`;
    case "recent_tags":
      return `${t.memory.recentTags}: ${list(reason.tags.map((tag) => `#${tag}`))}`;
    case "recent_words":
      return `${t.memory.recentWords}: ${list(reason.words)}`;
    case "often_opened":
      return `${t.memory.opened}: ${reason.times}`;
    case "not_seen":
      return `${t.memory.notSeen} ${new Intl.RelativeTimeFormat(locale(lang), { numeric: "always" }).format(
        reason.days >= 60 ? -Math.floor(reason.days / 30) : -reason.days,
        reason.days >= 60 ? "month" : "day",
      )}`;
    case "shared_tags":
      return `${t.reasonTags}: ${list(reason.tags.map((tag) => `#${tag}`))}`;
    case "shared_words":
      return `${t.reasonWords}: ${list(reason.words)}`;
    case "near_link":
      return t.reasonNear;
  }
}

/** A size in the largest unit that keeps it readable. */
export function formatSize(bytes: number, lang: "en" | "ar") {
  const units = lang === "ar" ? ["بايت", "ك.ب", "م.ب", "ج.ب"] : ["B", "KB", "MB", "GB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value < 10 && unit > 0 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`;
}
