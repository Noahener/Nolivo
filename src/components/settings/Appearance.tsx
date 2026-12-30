import { RotateCcw } from "lucide-react";
import { useApp } from "../../context";
import { ACCENTS, type Appearance as Choice, DEFAULT_APPEARANCE } from "../../lib/accent";
import type { Theme } from "../../lib/preferences";
import Button from "../Button";

const THEMES: Theme[] = ["system", "light", "dark"];

export interface AppearanceProps {
  theme: Theme;
  onTheme: (theme: Theme) => void;
  appearance: Choice;
  onAppearance: (value: Choice) => void;
}

/** Changes show at once and are kept for the whole app. */
export default function Appearance({ theme, onTheme, appearance, onAppearance }: AppearanceProps) {
  const { t } = useApp();
  return (
    <>
      <fieldset className="choices">
        <legend>{t.settings.theme}</legend>
        {THEMES.map((name) => (
          <label key={name}>
            <input type="radio" name="theme" checked={theme === name} onChange={() => onTheme(name)} />
            {t.themes[name]}
          </label>
        ))}
      </fieldset>
      <fieldset className="choices">
        <legend>{t.settings.accent}</legend>
        {[...ACCENTS, "custom" as const].map((accent) => (
          <label key={accent}>
            <input
              type="radio"
              name="accent"
              checked={appearance.accent === accent}
              onChange={() => onAppearance({ ...appearance, accent })}
            />
            {accent !== "custom" && <span className={`swatch swatch-${accent}`} aria-hidden />}
            {t.settings.accents[accent]}
          </label>
        ))}
      </fieldset>
      {appearance.accent === "custom" && (
        <div className="field">
          <input
            type="color"
            aria-label={t.settings.accents.custom}
            value={appearance.custom}
            onChange={(e) => onAppearance({ accent: "custom", custom: e.target.value })}
          />
          <p className="meta">{t.settings.customHelp}</p>
        </div>
      )}
      <Button
        icon={RotateCcw}
        onClick={() => {
          onTheme("system");
          onAppearance(DEFAULT_APPEARANCE);
        }}
      >
        {t.settings.reset}
      </Button>
    </>
  );
}
