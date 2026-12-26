import { envUrl, runtimeConfig, signInUrl } from "@overbuilt/runtime";

/** Where Tasks lives; signing in from this site lands there. */
export const TASKS_URL = `${envUrl("VITE_TASKS_URL", "http://localhost:5174")}/`;

/** The source, which is public. */
export const GITHUB_URL = "https://github.com/overbuilt-sh/overbuilt.sh";

/** The shared sign-in screen (the SSO app). Someone already signed in goes straight through. */
export const SIGN_IN_URL = signInUrl(TASKS_URL);
/** Where someone picks and pays for a plan. */
export const PLAN_URL = `${runtimeConfig().ssoUrl}/plan`;
export const SIGN_UP_URL = `${runtimeConfig().ssoUrl}/sign-up?return_to=${encodeURIComponent(TASKS_URL)}`;
