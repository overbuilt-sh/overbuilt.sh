import type { CSSProperties } from "react";
import { logoFor } from "./logo";

const FILES = import.meta.glob<string>("./logos/*.svg", { eager: true, query: "?url", import: "default" });

/** A connected app's logo, or its initial when we don't have one. */
export function AppLogo({ name }: { name: string }) {
  const file = logoFor(name);
  const src = file ? FILES[`./logos/${file}.svg`] : undefined;
  return (
    <span className="connections-mark" aria-hidden="true">
      {!src ? (
        name.trim().charAt(0).toUpperCase()
      ) : file?.endsWith("-color") ? (
        <img className="connections-logo" src={src} alt="" />
      ) : (
        // One-colour logos are a mask, so they follow the theme.
        <span className="connections-logo connections-logo-mono" style={{ "--logo": `url("${src}")` } as CSSProperties} />
      )}
    </span>
  );
}
