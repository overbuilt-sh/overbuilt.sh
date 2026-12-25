import { OverbuiltMark, OverbuiltWordmark } from "@overbuilt/ui";
import { EARLY_ACCESS_ID } from "../features/early-access/EarlyAccess";
import { TASKS_ID } from "../features/tasks/Tasks";
import { ThemeSwitch } from "../features/theme/ThemeSwitch";
import { GITHUB_URL, SIGN_IN_URL } from "../links";

export type Page = "home" | "type";

export function Header() {
  return (
    <header className="www-header">
      <a href="/" className="www-brand" aria-label="Overbuilt home">
        <OverbuiltWordmark />
      </a>
      <nav className="www-header-nav" aria-label="Main">
        <a className="www-header-link" href={`/#${TASKS_ID}`}>
          Tasks
        </a>
        <a className="www-header-link" href={GITHUB_URL}>
          GitHub
        </a>
        <a className="www-header-cta" href={SIGN_IN_URL}>
          Sign in
        </a>
      </nav>
    </header>
  );
}

type Link = { label: string; href: string; page?: Page };

const COLUMNS: { title: string; links: Link[] }[] = [
  {
    title: "Overbuilt",
    links: [
      { label: "Tasks", href: `/#${TASKS_ID}` },
      { label: "Early access", href: `/#${EARLY_ACCESS_ID}` },
      { label: "Overbuilt Type", href: "/type/", page: "type" },
      { label: "GitHub", href: GITHUB_URL },
      { label: "Sign in", href: SIGN_IN_URL },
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
        <span>Overbuilt © {new Date().getFullYear()} · No ads, no cookies. We just count visits.</span>
        <ThemeSwitch />
      </div>
    </footer>
  );
}
