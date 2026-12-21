import { OverbuiltMark, OverbuiltWordmark } from "@overbuilt/ui";
import { EARLY_ACCESS_ID } from "../features/early-access/EarlyAccess";
import { ThemeSwitch } from "../features/theme/ThemeSwitch";

export type Page = "home" | "type";

export function Header({ page }: { page: Page }) {
  return (
    <header className="www-header">
      <a href="/" className="www-brand" aria-label="Overbuilt home">
        <OverbuiltWordmark />
      </a>
      <a
        className="www-header-cta"
        href={page === "home" ? `#${EARLY_ACCESS_ID}` : `/#${EARLY_ACCESS_ID}`}
        onClick={(e) => {
          // On the home page, scroll to the form and put the cursor in it.
          const input = document.getElementById("early-email");
          if (!input) return;
          e.preventDefault();
          input.scrollIntoView({ behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth", block: "center" });
          input.focus({ preventScroll: true });
        }}
      >
        Get early access
      </a>
    </header>
  );
}

type Link = { label: string; href: string; page?: Page };

const COLUMNS: { title: string; links: Link[] }[] = [
  {
    title: "Overbuilt",
    links: [
      { label: "Early access", href: `/#${EARLY_ACCESS_ID}` },
      { label: "Overbuilt Type", href: "/type/", page: "type" },
    ],
  },
];

export function Footer({ page }: { page: Page }) {
  return (
    <footer className="www-footer">
      <div className="www-footer-grid">
        <div className="www-footer-brand">
          <a href="/" aria-label="Overbuilt home">
            <OverbuiltMark />
          </a>
          <p>Simple problems, unreasonable engineering.</p>
        </div>
        {COLUMNS.map((column) => (
          <nav key={column.title} aria-label={column.title}>
            <h2>{column.title}</h2>
            <ul>
              {column.links.map((link) => (
                <li key={link.label}>
                  <a href={link.href} aria-current={link.page === page ? "page" : undefined}>
                    {link.label}
                  </a>
                </li>
              ))}
            </ul>
          </nav>
        ))}
      </div>
      <div className="www-footer-bottom">
        <span>Overbuilt © {new Date().getFullYear()} · No trackers, no cookies.</span>
        <ThemeSwitch />
      </div>
    </footer>
  );
}
