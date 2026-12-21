import { useState } from "react";

const FONT_CSS = '<link rel="stylesheet" href="https://cdn.overbuilt.sh/fonts/v1/font.css">';
const CSS_USAGE = `font-family: "Overbuilt Display", sans-serif;
font-family: "Overbuilt Sans", sans-serif;
font-family: "Overbuilt Mono", monospace;`;
const GLYPHS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789 &@#?!%*(){}[]<>→✓";

type Family = {
  id: string;
  name: string;
  note: string;
  className: string;
  font: string;
  sample: string;
  weights: { label: string; weight: number }[];
};

const FAMILIES: Family[] = [
  {
    id: "display",
    name: "Overbuilt Display",
    note: "Headlines. Tight, loud, one weight.",
    className: "www-type-display",
    font: "var(--font-display)",
    sample: "Unreasonable engineering.",
    weights: [{ label: "Bold", weight: 700 }],
  },
  {
    id: "sans",
    name: "Overbuilt Sans",
    note: "Everything you read. Interfaces and long text.",
    className: "www-type-sans",
    font: "var(--font-sans)",
    sample: "A machine of two thousand parts, built to tick one box.",
    weights: [
      { label: "Regular", weight: 400 },
      { label: "Medium", weight: 500 },
      { label: "Bold", weight: 700 },
    ],
  },
  {
    id: "mono",
    name: "Overbuilt Mono",
    note: "Code, labels and numbers that line up.",
    className: "www-type-mono",
    font: "var(--font-mono)",
    sample: "stage(08).plot({ tick: true }); // 9.6s",
    weights: [
      { label: "Regular", weight: 400 },
      { label: "Medium", weight: 500 },
      { label: "Bold", weight: 700 },
    ],
  },
];

/** The Overbuilt Type specimen: every sample is editable. */
export function TypePage() {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(FONT_CSS);
      setCopied(true);
      setTimeout(() => setCopied(false), 1600);
    } catch {
      setCopied(false);
    }
  };
  return (
    <>
      <section className="www-type-hero">
        <h1>
          Overbuilt
          <br />
          <span>Type.</span>
        </h1>
        <p>Three families drawn in-house: Display, Sans and Mono. Click any sample and type over it.</p>
      </section>

      {FAMILIES.map((family) => (
        <section key={family.id} className="www-family" aria-labelledby={`family-${family.id}`}>
          <header>
            <h2 id={`family-${family.id}`}>{family.name}</h2>
            <span>{family.note}</span>
          </header>
          <div
            className={family.className}
            contentEditable
            suppressContentEditableWarning
            spellCheck={false}
            role="textbox"
            aria-label={`${family.name} sample`}
          >
            {family.sample}
          </div>
          <div className="www-weights">
            {family.weights.map((w) => (
              <div key={w.label}>
                <b style={{ fontFamily: family.font, fontWeight: w.weight }}>Aa</b>
                <span>
                  {w.label} · {w.weight}
                </span>
              </div>
            ))}
          </div>
          <p className="www-glyphs" style={{ fontFamily: family.font }}>
            {GLYPHS}
          </p>
        </section>
      ))}

      <section className="www-use" id="use" aria-labelledby="use-title">
        <h2 id="use-title">Use them anywhere.</h2>
        <p>One stylesheet, served from our CDN. Free to use.</p>
        <div className="www-snippet">
          <code>{FONT_CSS}</code>
          <button type="button" onClick={copy}>
            {copied ? "Copied" : "Copy"}
          </button>
        </div>
        <pre>{CSS_USAGE}</pre>
      </section>
    </>
  );
}
