import { Link, navigate, useLocation, useSession, type NavSection, type ShellProps } from "@overbuilt/runtime";
import {
  Avatar,
  Button,
  ChevronsUpDownIcon,
  DropdownMenu,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  LogOutIcon,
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
import { useEffect, useRef, useState, type ComponentType, type ReactNode } from "react";
import { Logo } from "./Logo";
import "./shell.css";

/*
 * The accounts app's chrome. Two layouts: "auth" centers a single card for
 * sign-in and email landings; "app" has a sidebar (a drawer on small
 * screens) built from the features' nav entries.
 */

export function Shell({ layout, nav, slots, children }: ShellProps) {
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
    return <AuthLayout>{children}</AuthLayout>;
  }
  return (
    <AppLayout nav={nav} banners={slots.banner ?? []}>
      {children}
    </AppLayout>
  );
}

function SkipLink() {
  return (
    <a className="shell-skip" href="#main-content">
      Skip to content
    </a>
  );
}

function AuthLayout({ children }: { children: ReactNode }) {
  return (
    <div className="shell-auth">
      <SkipLink />
      <header className="shell-auth-header">
        <Link to="/" className="shell-brand" aria-label="Overbuilt Accounts home">
          <Logo />
          <span>Overbuilt</span>
        </Link>
        <ThemeToggle />
      </header>
      <main id="main-content" tabIndex={-1} className="shell-auth-main">
        {children}
      </main>
      <footer className="shell-auth-footer">overbuilt.sh</footer>
    </div>
  );
}

function AppLayout({ nav, banners, children }: { nav: NavSection[]; banners: Array<{ featureId: string; Component: ComponentType }>; children: ReactNode }) {
  const [drawerOpen, setDrawerOpen] = useState(false);
  const drawerRef = useRef<HTMLDialogElement>(null);
  const { pathname } = useLocation();

  useEffect(() => {
    const dialog = drawerRef.current;
    if (!dialog) return;
    if (drawerOpen && !dialog.open) dialog.showModal();
    if (!drawerOpen && dialog.open) dialog.close();
  }, [drawerOpen]);

  // Close the drawer after navigating from it.
  useEffect(() => setDrawerOpen(false), [pathname]);

  return (
    <div className="shell-app">
      <SkipLink />
      <aside className="shell-sidebar" aria-label="Main">
        <Sidebar nav={nav} />
      </aside>

      <header className="shell-topbar">
        <Button variant="ghost" size="icon" aria-label="Open menu" onClick={() => setDrawerOpen(true)}>
          <MenuIcon />
        </Button>
        <Link to="/" className="shell-brand" aria-label="Overbuilt Accounts home">
          <Logo />
          <span>Accounts</span>
        </Link>
        <UserMenu compact />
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
          <Sidebar nav={nav} />
        </div>
      </dialog>

      <main id="main-content" tabIndex={-1} className="shell-main">
        <div className="shell-content">
          {banners.length > 0 ? (
            <div className="shell-banners">
              {banners.map(({ featureId, Component }) => (
                <Component key={featureId} />
              ))}
            </div>
          ) : null}
          {children}
        </div>
      </main>
    </div>
  );
}

function Sidebar({ nav }: { nav: NavSection[] }) {
  return (
    <div className="shell-sidebar-inner">
      <Link to="/" className="shell-brand shell-sidebar-brand" aria-label="Overbuilt Accounts home">
        <Logo />
        <span>
          Overbuilt <span className="shell-brand-sub">Accounts</span>
        </span>
      </Link>
      <nav className="shell-nav" aria-label="Sections">
        {nav.map((section) => (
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
      <div className="shell-sidebar-footer">
        <UserMenu />
      </div>
    </div>
  );
}

const THEMES: Array<{ value: ThemePreference; label: string; icon: ReactNode }> = [
  { value: "light", label: "Light", icon: <SunIcon /> },
  { value: "dark", label: "Dark", icon: <MoonIcon /> },
  { value: "system", label: "System", icon: <MonitorIcon /> },
];

function UserMenu({ compact = false }: { compact?: boolean }) {
  const session = useSession();
  const [theme, setTheme] = useTheme();
  const user = session.user;
  if (!user) return null;
  const name = user.displayName || user.email || "You";

  const signOut = async () => {
    try {
      await session.signOut();
      navigate("/sign-in", { replace: true });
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
      <DropdownMenuItem icon={<UserIcon />} href="/profile" onSelect={() => navigate("/profile")}>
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
