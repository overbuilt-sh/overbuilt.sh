import type { CSSProperties } from "react";
import { logoFor } from "./logo";
import "./app-logo.css";

const FILES = import.meta.glob<string>("./logos/*.svg", { eager: true, query: "?url", import: "default" });

/** An app's logo, or its initial when we don't have one. */
export function AppLogo({ name }: { name: string }) {
  const file = logoFor(name);
  const src = file ? FILES[`./logos/${file}.svg`] : undefined;
  return (
    <span className="ob-app-logo" aria-hidden="true">
      {!src ? (
        name.trim().charAt(0).toUpperCase()
      ) : file?.endsWith("-color") ? (
        <img className="ob-app-logo-image" src={src} alt="" />
      ) : (
        // One-colour logos are a mask, so they follow the theme.
        <span className="ob-app-logo-image ob-app-logo-mono" style={{ "--logo": `url("${src}")` } as CSSProperties} />
      )}
    </span>
  );
}
