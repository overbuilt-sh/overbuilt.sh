/** "Chrome on macOS" from a User-Agent header. Deliberately rough: it's a label, not detection. */
export interface DeviceInfo {
  browser: string;
  os: string;
  mobile: boolean;
  label: string;
}

export function describeUserAgent(ua: string | null | undefined): DeviceInfo {
  if (!ua) return { browser: "", os: "", mobile: false, label: "Unknown device" };
  const browser = /Edg\//.test(ua)
    ? "Edge"
    : /OPR\/|Opera/.test(ua)
      ? "Opera"
      : /Firefox\//.test(ua)
        ? "Firefox"
        : /Chrome\/|CriOS\//.test(ua)
          ? "Chrome"
          : /Safari\//.test(ua) && /Version\//.test(ua)
            ? "Safari"
            : /^curl\//.test(ua)
              ? "curl"
              : /node|undici/i.test(ua)
                ? "Node.js"
                : "";
  const os = /iPhone|iPad|iPod/.test(ua)
    ? "iOS"
    : /Android/.test(ua)
      ? "Android"
      : /CrOS/.test(ua)
        ? "ChromeOS"
        : /Mac OS X|Macintosh/.test(ua)
          ? "macOS"
          : /Windows/.test(ua)
            ? "Windows"
            : /Linux/.test(ua)
              ? "Linux"
              : "";
  const mobile = /Mobile|iPhone|Android/.test(ua);
  const label = browser && os ? `${browser} on ${os}` : browser || os || ua.split(/[\s/]/)[0] || "Unknown device";
  return { browser, os, mobile, label };
}
