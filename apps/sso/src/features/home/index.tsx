import { Link, defineFeature, useUser } from "@overbuilt/runtime";
import { ArrowUpRightIcon, CheckSquareIcon, ChevronRightIcon, HomeIcon, KeyIcon, MonitorIcon, SparklesIcon, UserIcon } from "@overbuilt/ui";
import type { ComponentType, ReactNode } from "react";
import { TASKS_URL } from "../../env";
import { PageBody, PageHeader } from "../../components/page";
import "./home.css";

/* The signed-in home: a launcher for every Overbuilt app and shortcuts into the account. */

interface AppEntry {
  name: string;
  description: string;
  href: string;
  icon: ComponentType<{ className?: string }>;
}

const APPS: AppEntry[] = [
  {
    name: "Tasks",
    description: "To-dos with projects, sharing and an MCP server, so AI agents can work on them too.",
    href: TASKS_URL,
    icon: CheckSquareIcon,
  },
];

function greeting(): string {
  const hour = new Date().getHours();
  if (hour < 5) return "Good evening";
  if (hour < 12) return "Good morning";
  if (hour < 18) return "Good afternoon";
  return "Good evening";
}

function HomePage() {
  const user = useUser();
  const firstName = (user.displayName || "").split(/\s+/)[0];

  return (
    <>
      <PageHeader title={`${greeting()}${firstName ? `, ${firstName}` : ""}`} description={`Signed in as ${user.email}.`} />
      <PageBody width="narrow">

      <section aria-labelledby="apps-heading" className="home-section">
        <h2 id="apps-heading" className="home-section-title">
          Your apps
        </h2>
        <ul className="home-apps">
          {APPS.map((app) => (
            <li key={app.name}>
              <a className="home-app" href={app.href}>
                <span className="home-app-icon">
                  <app.icon />
                </span>
                <span className="home-app-body">
                  <span className="home-app-name">
                    {app.name}
                    <ArrowUpRightIcon />
                  </span>
                  <span className="home-app-description">{app.description}</span>
                  <span className="home-app-url">{new URL(app.href).host}</span>
                </span>
              </a>
            </li>
          ))}
          <li>
            <div className="home-app home-app-soon" aria-label="More apps coming soon">
              <span className="home-app-icon">
                <SparklesIcon />
              </span>
              <span className="home-app-body">
                <span className="home-app-name">More on the way</span>
                <span className="home-app-description">New Overbuilt apps use this same account. Nothing to set up.</span>
              </span>
            </div>
          </li>
        </ul>
      </section>

      <section aria-labelledby="account-heading" className="home-section">
        <h2 id="account-heading" className="home-section-title">
          Account
        </h2>
        <ul className="home-links">
          <Shortcut to="/profile" icon={<UserIcon />} title="Profile" description="Your name, email and password." />
          <Shortcut to="/sessions" icon={<MonitorIcon />} title="Sessions" description="Devices signed in to your account." />
          <Shortcut to="/tokens" icon={<KeyIcon />} title="API tokens" description="Scoped access for scripts and AI agents." />
        </ul>
      </section>
      </PageBody>
    </>
  );
}

function Shortcut({ to, icon, title, description }: { to: string; icon: ReactNode; title: string; description: string }) {
  return (
    <li>
      <Link to={to} className="home-link">
        <span className="home-link-icon">{icon}</span>
        <span className="home-link-body">
          <span className="home-link-title">{title}</span>
          <span className="home-link-description">{description}</span>
        </span>
        <ChevronRightIcon className="home-link-chevron" />
      </Link>
    </li>
  );
}

export const home = defineFeature({
  id: "home",
  routes: [{ path: "/", component: HomePage, title: "Home" }],
  nav: { label: "Home", icon: HomeIcon, order: 0 },
});
