// Mirrors crates/nolivo-core/src/web.rs.

export interface CaptureInfo {
  id: string;
  item_id: string;
  url: string;
  final_url: string;
  captured_at: number;
  status: "complete" | "partial";
  note: "" | "needs_scripts";
  title: string;
  author: string;
  publisher: string;
  size: number;
  missing: number;
}

export interface CaptureView {
  html: string;
  missing: { url: string; reason: string }[];
}

export interface TaskProgress {
  resources: number;
  bytes: number;
}
