import { envUrl } from "@overbuilt/runtime";

/** Where the other apps live, for the launcher. Set VITE_TASKS_URL in production builds. */
export const TASKS_URL = envUrl("VITE_TASKS_URL", import.meta.env.DEV ? "http://localhost:5174" : "https://tasks.overbuilt.sh");
