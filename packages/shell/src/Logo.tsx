/** The Overbuilt mark: stacked, shrinking layers. */
export function Logo({ size = 24 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" aria-hidden="true" className="shell-logo">
      <rect width="32" height="32" rx="8" fill="var(--primary)" />
      <rect x="8" y="8" width="16" height="4" rx="1.5" fill="var(--primary-foreground)" />
      <rect x="8" y="14" width="12" height="4" rx="1.5" fill="var(--primary-foreground)" opacity="0.75" />
      <rect x="8" y="20" width="8" height="4" rx="1.5" fill="var(--primary-foreground)" opacity="0.5" />
    </svg>
  );
}
