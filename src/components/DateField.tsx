import { useApp } from "../context";
import { locale } from "../i18n";
import type { DatePrecision } from "../types/item";

interface Props {
  precision: DatePrecision | null;
  date: string; // YYYY-MM-DD or ""
  onChange: (precision: DatePrecision | null, date: string) => void;
}

const today = () => {
  const now = new Date();
  const two = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
};

/** Month and year precision are stored as the first day of the period. */
const clamp = (date: string, precision: DatePrecision) =>
  precision === "day" ? date : `${date.slice(0, precision === "month" ? 7 : 4)}${precision === "month" ? "-01" : "-01-01"}`;

export default function DateField({ precision, date, onChange }: Props) {
  const { t, lang } = useApp();
  const [year = "", month = "01"] = date.split("-");
  const monthName = new Intl.DateTimeFormat(locale(lang), { month: "long" });

  return (
    <div className="row date-field">
      <select
        aria-label={t.whenHappened}
        value={precision ?? ""}
        onChange={(e) => {
          const next = (e.target.value || null) as DatePrecision | null;
          onChange(next, next ? clamp(date || today(), next) : "");
        }}
      >
        <option value="">{t.precision.none}</option>
        <option value="day">{t.precision.day}</option>
        <option value="month">{t.precision.month}</option>
        <option value="year">{t.precision.year}</option>
      </select>
      {precision === "day" && (
        <input type="date" aria-label={t.precision.day} value={date} onChange={(e) => onChange("day", e.target.value)} />
      )}
      {precision === "month" && (
        <select aria-label={t.month} value={month} onChange={(e) => onChange("month", `${year}-${e.target.value}-01`)}>
          {Array.from({ length: 12 }, (_, i) => (
            <option key={i} value={String(i + 1).padStart(2, "0")}>{monthName.format(new Date(2000, i, 1))}</option>
          ))}
        </select>
      )}
      {(precision === "month" || precision === "year") && (
        <input
          className="year"
          inputMode="numeric"
          dir="ltr"
          maxLength={4}
          aria-label={t.year}
          value={year}
          onChange={(e) => {
            const next = e.target.value.replace(/\D/g, "");
            onChange(precision, `${next}-${precision === "month" ? month : "01"}-01`);
          }}
        />
      )}
    </div>
  );
}
