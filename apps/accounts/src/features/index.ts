import type { Feature } from "@overbuilt/runtime";
import { apiExplorer } from "./api-explorer";
import { apiTokens } from "./api-tokens";
import { connectedApps } from "./connected-apps";
import { home } from "./home";
import { oauthConsent } from "./oauth-consent";
import { profile } from "./profile";
import { resetPassword } from "./reset-password";
import { sessionsFeature } from "./sessions";
import { signIn } from "./sign-in";
import { signUp } from "./sign-up";
import { verifyEmail } from "./verify-email";

/** accounts.overbuilt.sh is this list. Order matters only for features that share an id: the later one wins. */
export const features: Feature[] = [
  home,
  signIn,
  signUp,
  verifyEmail,
  resetPassword,
  profile,
  sessionsFeature,
  apiTokens,
  connectedApps,
  oauthConsent,
  ...apiExplorer,
];
