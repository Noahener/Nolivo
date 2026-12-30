import { Bug, Mail, ScrollText } from "lucide-react";
import { type MouseEvent, useState } from "react";
import { openLink } from "../../api/profiles";
import { useApp } from "../../context";
import Button from "../Button";
import Dialog from "../Dialog";
import { version } from "../../../package.json";

const LINKS: Record<"developer" | "repository" | "email", [url: string, shown: string]> = {
  developer: ["https://github.com/Noahener", "github.com/Noahener"],
  email: ["mailto:noahworks@proton.me", "noahworks@proton.me"],
  repository: ["https://github.com/Noahener/nolivo", "github.com/Noahener/nolivo"],
};

export default function About() {
  const { t, fail } = useApp();
  const [notices, setNotices] = useState<string | null>(null);
  // Large, so it is loaded only when asked for. It is part of the app.
  const showNotices = () =>
    import("../../../THIRD-PARTY-NOTICES.txt?raw").then((file) => setNotices(file.default), fail);
  const link = (key: keyof typeof LINKS) => (
    <a
      href={LINKS[key][0]}
      dir="ltr"
      onClick={(e: MouseEvent) => {
        // Opened by the system's browser or mail program, never inside the app.
        e.preventDefault();
        openLink(key).catch(fail);
      }}
    >
      {LINKS[key][1]}
    </a>
  );
  return (
    <>
      <div className="about-brand">
        <img src="/nolivo.svg" alt="" width={40} height={40} />
        <div>
          <h2>Nolivo</h2>
          <p className="meta">{t.onboarding.tagline}</p>
          <p className="meta">{t.settings.version} <span dir="ltr">{version}</span></p>
        </div>
      </div>
      <section className="panel">
        <h2>{t.bug.title}</h2>
        <p>{t.bug.help}</p>
        <div className="row-actions">
          <Button icon={Bug} onClick={() => openLink("bug").catch(fail)}>{t.bug.report}</Button>
          <Button variant="quiet" icon={Mail} onClick={() => openLink("bug_email").catch(fail)}>{t.bug.byEmail}</Button>
        </div>
      </section>
      <section className="panel">
        <h2>{t.credits.title}</h2>
        <dl className="credits">
          <dt>{t.credits.developer}</dt><dd>{t.credits.name}</dd>
          <dt>{t.credits.github}</dt><dd>{link("developer")}</dd>
          <dt>{t.credits.email}</dt><dd>{link("email")}</dd>
          <dt>{t.credits.project}</dt><dd>Nolivo</dd>
          <dt>{t.credits.repository}</dt><dd>{link("repository")}</dd>
        </dl>
        <p className="meta" dir="ltr">{t.credits.rights}</p>
        <Button variant="quiet" icon={ScrollText} onClick={showNotices}>{t.credits.licenses}</Button>
      </section>
      {notices !== null && (
        <Dialog labelledBy="notices-title" className="notices" onClose={() => setNotices(null)}>
          <h2 id="notices-title">{t.credits.licenses}</h2>
          <pre tabIndex={0} dir="ltr">{notices}</pre>
          <Button data-autofocus onClick={() => setNotices(null)}>{t.credits.close}</Button>
        </Dialog>
      )}
    </>
  );
}
