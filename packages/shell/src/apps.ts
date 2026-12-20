import { envUrl, runtimeConfig } from "@overbuilt/runtime";
import { CheckSquareIcon, UserIcon } from "@overbuilt/ui";
import type { ComponentType } from "react";

/*
 * Every Overbuilt app, for the app switcher and for links between apps (the
 * user menu's Profile goes to accounts from anywhere). Each origin comes from
 * a VITE_* variable in production builds; development uses the local ports.
 */

export type AppId = "accounts" | "tasks";

export interface AppInfo {
  id: AppId;
  name: string;
  description: string;
  icon: ComponentType<{ className?: string }>;
  /** The app's origin, without a trailing slash. */
  url: string;
}

const dev = Boolean(import.meta.env?.DEV);

export function overbuiltApps(): AppInfo[] {
  return [
    {
      id: "accounts",
      name: "Accounts",
      description: "Your profile, devices and API tokens",
      icon: UserIcon,
      url: runtimeConfig().accountsUrl,
    },
    {
      id: "tasks",
      name: "Tasks",
      description: "Projects and to-dos, shared",
      icon: CheckSquareIcon,
      url: envUrl("VITE_TASKS_URL", dev ? "http://localhost:5174" : "https://tasks.overbuilt.sh"),
    },
  ];
}

/**
 * A link to a page of `target` from inside `current`: a path when they're the
 * same app (client-side navigation), else an absolute URL.
 */
export function appHref(current: AppId, target: AppId, path = "/"): string {
  if (current === target) return path;
  const app = overbuiltApps().find((a) => a.id === target);
  return `${app?.url ?? ""}${path}`;
}
