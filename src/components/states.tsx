import { CircleAlert, LoaderCircle, type LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { useApp } from "../context";
import Button from "./Button";

interface EmptyProps {
  icon: LucideIcon;
  title: string;
  children?: ReactNode;
}

export function EmptyState({ icon: Icon, title, children }: EmptyProps) {
  return (
    <div className="state">
      <Icon size={24} strokeWidth={1.5} aria-hidden />
      <h2>{title}</h2>
      {children}
    </div>
  );
}

export function LoadingState({ label }: { label?: string }) {
  const { t } = useApp();
  return (
    <div className="state" role="status">
      <LoaderCircle size={20} className="spin" aria-hidden />
      <p>{label ?? t.loading}</p>
    </div>
  );
}

export function ErrorState({ onRetry }: { onRetry: () => void }) {
  const { t } = useApp();
  return (
    <div className="state error-state">
      <CircleAlert size={24} strokeWidth={1.5} aria-hidden />
      <p>{t.loadFailed}</p>
      <Button onClick={onRetry}>{t.retry}</Button>
    </div>
  );
}
