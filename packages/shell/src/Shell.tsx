import { Link, navigate, signInUrl, useLocation, useSession, type NavSection, type ShellProps } from "@overbuilt/runtime";
import {
  Avatar,
  Button,
  CheckIcon,
  ChevronsUpDownIcon,
  DropdownMenu,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  LogOutIcon,
  OverbuiltWordmark,
  MenuIcon,
  MonitorIcon,
  MoonIcon,
  SunIcon,
  UserIcon,
  XIcon,
  toast,
  useTheme,
  type ThemePreference,
} from "@overbuilt/ui";
import { useEffect, useRef, useState, type CSSProperties, type ComponentType, type ReactNode } from "react";
import { appHref, overbuiltApps, type AppId } from "./apps";
import { Logo } from "./Logo";
import "./shell.css";

/*
 * The chrome every Overbuilt app shares. Two layouts: "auth" centers a single
 * card for sign-in and email landings; "app" (and any other name) has a
 * sidebar, a drawer on small screens, built from the features' nav entries.
 *
 * Features add to it through slots:
 * - "banner": above the page content;
 * - "sidebar": below the nav, for dynamic lists such as projects;
 * - "header": small actions beside the brand, such as a notifications button.
 */

export interface ShellOptions {
  /** Which app this is, for the switcher and cross-app links. */
  app: AppId;
  /** The app's short name, shown beside the logo: "Accounts". */
  name: string;
  /** The content column's max width. Default 60rem. */
  contentWidth?: string;
}

type Slot = Array<{ featureId: string; Component: ComponentType }>;

export function createShell({ app, name, contentWidth }: ShellOptions): ComponentType<ShellProps> {
  function Shell({ layout, nav, slots, children }: ShellProps) {
    const session = useSession();
    // While the session loads, app routes render their own spinner with no chrome, so neither layout flashes.
    if (layout !== "auth" && session.status === "loading") {
      return (
        <main id="main-content" tabIndex={-1} className="shell-loading">
          {children}
        </main>
      );
    }
    if (layout === "auth" || session.status !== "authenticated") {
      return (
        <AuthLayout app={app} name={name}>
          {children}
        </AuthLayout>
      );
    }
    return (
      <AppLayout app={app} name={name} nav={nav} slots={slots} layout={layout} contentWidth={contentWidth}>
        {children}
      </AppLayout>
    );
  }
  Shell.displayName = "Shell";
  return Shell;
}

function SkipLink() {
  return (
    <a className="shell-skip" href="#main-content">
      Skip to content
    </a>
  );
}

function AuthLayout({ app, name, children }: { app: AppId; name: string; children: ReactNode }) {
  return (
    <div className="shell-auth">
      <SkipLink />
      <header className="shell-auth-header">
        <Link to="/" className="shell-brand" aria-label={`Overbuilt ${name} home`}>
          <OverbuiltWordmark className="shell-auth-wordmark" title="Overbuilt" />
        </Link>
        <ThemeToggle />
      </header>
      <main id="main-content" tabIndex={-1} className="shell-auth-main" data-app={app}>
        {children}
      </main>
      <footer className="shell-auth-footer">overbuilt.sh</footer>
    </div>
  );
}

function AppLayout({
  app,
  name,
  nav,
  slots,
  layout,
  contentWidth,
  children,
}: {
  app: AppId;
  name: string;
  nav: NavSection[];
  slots: Record<string, Slot>;
  layout: string;
  contentWidth: string | undefined;
  children: ReactNode;
}) {
  const [drawerOpen, setDrawerOpen] = useState(false);
  const drawerRef = useRef<HTMLDialogElement>(null);
  const { pathname } = useLocation();
  const banners = slots.banner ?? [];

  useEffect(() => {
    const dialog = drawerRef.current;
    if (!dialog) return;
    if (drawerOpen && !dialog.open) dialog.showModal();
    if (!drawerOpen && dialog.open) dialog.close();
  }, [drawerOpen]);

  // Close the drawer after navigating from it.
  useEffect(() => setDrawerOpen(false), [pathname]);

  return (
    <div className="shell-app" data-layout={layout} style={contentWidth ? ({ "--shell-content-w": contentWidth } as CSSProperties) : undefined}>
      <SkipLink />
      <aside className="shell-sidebar" aria-label="Main">
        <Sidebar app={app} name={name} nav={nav} slots={slots} />
      </aside>

      <header className="shell-topbar">
        <Button variant="ghost" size="icon" aria-label="Open menu" onClick={() => setDrawerOpen(true)}>
          <MenuIcon />
        </Button>
        <Link to="/" className="shell-brand" aria-label={`Overbuilt ${name} home`}>
          <Logo />
          <span>
            Overbuilt <span className="shell-brand-sub">{name}</span>
          </span>
        </Link>
        <SlotList slot={slots.header} className="shell-header-slot" />
        <UserMenu app={app} compact />
      </header>

      <dialog
        ref={drawerRef}
        className="shell-drawer"
        aria-label="Menu"
        onClose={() => setDrawerOpen(false)}
        onMouseDown={(e) => e.target === e.currentTarget && setDrawerOpen(false)}
      >
        <div className="shell-drawer-panel">
          <Button variant="ghost" size="icon-sm" className="shell-drawer-close" aria-label="Close menu" onClick={() => setDrawerOpen(false)}>
            <XIcon />
          </Button>
          {drawerOpen ? <Sidebar app={app} name={name} nav={nav} slots={slots} inDrawer /> : null}
        </div>
      </dialog>

      <main id="main-content" tabIndex={-1} className="shell-main">
        <div className="shell-content">
          {banners.length > 0 ? <SlotList slot={banners} className="shell-banners" /> : null}
          {children}
        </div>
      </main>
    </div>
  );
}

function SlotList({ slot, className }: { slot: Slot | undefined; className: string }) {
  if (!slot || slot.length === 0) return null;
  return (
    <div className={className}>
      {slot.map(({ featureId, Component }) => (
        <Component key={featureId} />
      ))}
    </div>
  );
}

function Sidebar({ app, name, nav, slots, inDrawer = false }: { app: AppId; name: string; nav: NavSection[]; slots: Record<string, Slot>; inDrawer?: boolean }) {
  return (
    <div className="shell-sidebar-inner">
      <div className="shell-sidebar-head">
        <AppSwitcher app={app} name={name} />
        {/* The drawer's close button sits where header actions would; the topbar already shows them on mobile. */}
        {inDrawer ? null : <SlotList slot={slots.header} className="shell-header-slot" />}
      </div>
      {/* Entries without a section first, then what features add (such as a project list), then named sections. */}
      <NavSections label="Main" sections={nav.filter((s) => !s.section)} />
      <SlotList slot={slots.sidebar} className="shell-sidebar-slot" />
      <NavSections label="More" sections={nav.filter((s) => s.section)} />
      <div className="shell-sidebar-footer">
        <UserMenu app={app} />
      </div>
    </div>
  );
}

function NavSections({ label, sections }: { label: string; sections: NavSection[] }) {
  if (sections.length === 0) return null;
  return (
    <nav className="shell-nav" aria-label={label}>
      {sections.map((section) => (
        <div className="shell-nav-section" key={section.section || "main"}>
          {section.section ? <p className="shell-nav-heading">{section.section}</p> : null}
          <ul>
            {section.items.map((item) => {
              const Icon = item.icon;
              return (
                <li key={`${item.featureId}:${item.path}`}>
                  <Link to={item.path} exact={item.exact} className="shell-nav-link">
                    {Icon ? <Icon /> : null}
                    <span>{item.label}</span>
                  </Link>
                </li>
              );
            })}
          </ul>
        </div>
      ))}
    </nav>
  );
}

/** The brand, which opens a menu of every Overbuilt app. */
function AppSwitcher({ app, name }: { app: AppId; name: string }) {
  const apps = overbuiltApps();
  return (
    <DropdownMenu
      label="Overbuilt apps"
      className="shell-switcher"
      trigger={
        <button type="button" className="shell-switcher-trigger" aria-label={`Overbuilt ${name}. Switch app`}>
          <Logo />
          <span className="shell-switcher-text">
            Overbuilt <span className="shell-brand-sub">{name}</span>
          </span>
          <ChevronsUpDownIcon />
        </button>
      }
    >
      <DropdownMenuLabel>Overbuilt apps</DropdownMenuLabel>
      {apps.map((a) => (
        <DropdownMenuItem
          key={a.id}
          icon={<a.icon />}
          href={a.id === app ? "/" : `${a.url}/`}
          onSelect={a.id === app ? () => navigate("/") : undefined}
          shortcut={a.id === app ? <CheckIcon aria-label="Current app" /> : undefined}
        >
          <span className="shell-switcher-item">
            <strong>{a.name}</strong>
            <span>{a.description}</span>
          </span>
        </DropdownMenuItem>
      ))}
    </DropdownMenu>
  );
}

const THEMES: Array<{ value: ThemePreference; label: string; icon: ReactNode }> = [
  { value: "light", label: "Light", icon: <SunIcon /> },
  { value: "dark", label: "Dark", icon: <MoonIcon /> },
  { value: "system", label: "System", icon: <MonitorIcon /> },
];

function UserMenu({ app, compact = false }: { app: AppId; compact?: boolean }) {
  const session = useSession();
  const [theme, setTheme] = useTheme();
  const user = session.user;
  if (!user) return null;
  const name = user.displayName || user.email || "You";
  const profile = appHref(app, "accounts", "/profile");

  const signOut = async () => {
    try {
      await session.signOut();
      navigate(signInUrl(`${window.location.origin}/`), { replace: true });
    } catch {
      toast.error("Couldn't sign out", "Check your connection and try again.");
    }
  };

  return (
    <DropdownMenu
      align={compact ? "end" : "start"}
      side={compact ? "bottom" : "top"}
      label="Account"
      className={compact ? undefined : "shell-user-menu"}
      trigger={
        compact ? (
          <Button variant="ghost" size="icon" aria-label={`Account menu for ${name}`}>
            <Avatar name={name} size="sm" />
          </Button>
        ) : (
          <button type="button" className="shell-user-trigger" aria-label={`Account menu for ${name}`}>
            <Avatar name={name} />
            <span className="shell-user-text">
              <strong>{name}</strong>
              <span>{user.email}</span>
            </span>
            <ChevronsUpDownIcon />
          </button>
        )
      }
    >
      <DropdownMenuLabel>
        <strong>{name}</strong>
        <span>{user.email}</span>
      </DropdownMenuLabel>
      <DropdownMenuSeparator />
      <DropdownMenuItem icon={<UserIcon />} href={profile} onSelect={app === "accounts" ? () => navigate(profile) : undefined}>
        Profile
      </DropdownMenuItem>
      <DropdownMenuSeparator />
      <DropdownMenuLabel>Theme</DropdownMenuLabel>
      {THEMES.map((t) => (
        <DropdownMenuItem key={t.value} icon={t.icon} onSelect={() => setTheme(t.value)} shortcut={theme === t.value ? "✓" : undefined}>
          {t.label}
        </DropdownMenuItem>
      ))}
      <DropdownMenuSeparator />
      <DropdownMenuItem icon={<LogOutIcon />} onSelect={() => void signOut()}>
        Sign out
      </DropdownMenuItem>
    </DropdownMenu>
  );
}

function ThemeToggle() {
  const [theme, setTheme] = useTheme();
  const current = THEMES.find((t) => t.value === theme) ?? THEMES[2]!;
  return (
    <DropdownMenu
      align="end"
      label="Theme"
      trigger={
        <Button variant="ghost" size="icon" aria-label={`Theme: ${current.label}`} title={`Theme: ${current.label}`}>
          {current.icon}
        </Button>
      }
    >
      {THEMES.map((t) => (
        <DropdownMenuItem key={t.value} icon={t.icon} onSelect={() => setTheme(t.value)} shortcut={theme === t.value ? "✓" : undefined}>
          {t.label}
        </DropdownMenuItem>
      ))}
    </DropdownMenu>
  );
}
