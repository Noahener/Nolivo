import { useState } from "react";
import { setAside } from "../api/vault";
import { useApp } from "../context";
import { useAction } from "../lib/useAction";
import Button from "./Button";

/** The way out when an archive cannot be used: move it away, delete nothing. */
export default function SetAside({ onDone }: { onDone: () => void }) {
  const { t } = useApp();
  const [sure, setSure] = useState(false);
  const { busy, run } = useAction();
  return (
    <section className="panel">
      <h2>{t.security.setAsideTitle}</h2>
      <p>{t.security.setAsideHelp}</p>
      <label className="check">
        <input type="checkbox" checked={sure} onChange={(e) => setSure(e.target.checked)} />
        {t.security.setAsideSure}
      </label>
      <Button busy={busy} disabled={!sure} onClick={() => run(async () => { await setAside(); onDone(); })}>
        {t.security.setAside}
      </Button>
    </section>
  );
}
