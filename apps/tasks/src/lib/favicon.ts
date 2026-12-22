/**
 * Where a site's icon usually is, most common first. They're asked for from the
 * site itself, never a favicon service, so no third party learns which links a
 * task has. Always https: the app is, and browsers block plain http images.
 */
export function faviconUrls(link: string): string[] {
  let url: URL;
  try {
    url = new URL(link);
  } catch {
    return [];
  }
  if (url.protocol !== "https:" && url.protocol !== "http:") return [];
  // An http link's port speaks http, so it's no use over https.
  const host = url.protocol === "https:" ? url.host : url.hostname;
  return ["/favicon.ico", "/favicon.svg", "/apple-touch-icon.png", "/favicon.png"].map((path) => `https://${host}${path}`);
}
