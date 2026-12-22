import { LinkIcon } from "@overbuilt/ui";
import { useState } from "react";
import { faviconUrls } from "../lib/favicon";

/** A link's site icon. The link icon shows until one loads, and stays if none does. */
export function Favicon({ url }: { url: string }) {
  const urls = faviconUrls(url);
  const [attempt, setAttempt] = useState(0);
  const [loaded, setLoaded] = useState(false);
  const src = urls[attempt];
  return (
    <span className="tk-favicon" data-loaded={loaded || undefined} aria-hidden="true">
      {loaded ? null : <LinkIcon />}
      {src ? (
        <img
          key={src}
          src={src}
          alt=""
          referrerPolicy="no-referrer"
          decoding="async"
          onLoad={() => setLoaded(true)}
          onError={() => setAttempt((n) => n + 1)}
        />
      ) : null}
    </span>
  );
}
