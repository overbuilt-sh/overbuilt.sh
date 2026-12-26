import type { Feature } from "@overbuilt/runtime";
import { apiTokens } from "./api-tokens";
import { connectedApps } from "./connected-apps";
import { home } from "./home";
import { oauthConsent } from "./oauth-consent";
import { plan } from "./plan";
import { planAdmin } from "./plan-admin";
import { profile } from "./profile";
import { resetPassword } from "./reset-password";
import { sessionsFeature } from "./sessions";
import { signIn } from "./sign-in";
import { signUp } from "./sign-up";
import { verifyEmail } from "./verify-email";

/** sso.overbuilt.sh is this list. Order matters only for features that share an id: the later one wins. */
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
  plan,
  planAdmin,
];
