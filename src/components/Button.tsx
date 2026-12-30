import { LoaderCircle, type LucideIcon } from "lucide-react";
import type { ButtonHTMLAttributes } from "react";

type Props = ButtonHTMLAttributes<HTMLButtonElement> & {
  /** Visual weight. Default is a bordered secondary button. */
  variant?: "primary" | "quiet" | "destructive";
  icon?: LucideIcon;
  /** Shows a spinner and disables the button. */
  busy?: boolean;
  compact?: boolean;
  /** Turns the button into an icon button; used as its accessible name. */
  label?: string;
  flipIcon?: boolean;
};

export default function Button({
  variant, icon: Icon, busy, compact, label, flipIcon, className, children, disabled, type = "button", ...rest
}: Props) {
  const classes = [variant, compact && "compact", label && "icon-only", className].filter(Boolean).join(" ");
  const size = compact ? 14 : 16;
  return (
    <button
      type={type}
      className={classes || undefined}
      disabled={disabled || busy}
      aria-label={label}
      title={label}
      {...rest}
    >
      {busy ? (
        <LoaderCircle size={size} className="spin" aria-hidden />
      ) : (
        Icon && <Icon size={size} className={flipIcon ? "flip-rtl" : undefined} aria-hidden />
      )}
      {children}
    </button>
  );
}
