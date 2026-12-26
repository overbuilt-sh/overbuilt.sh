import { AccountsClient, BillingAdminClient, BillingClient, OAuthClient, SessionsClient, TokensClient } from "@contracts/identity/v1/client";
import { ProjectsClient } from "@contracts/tasks/v1/client";
import { createClient } from "@overbuilt/runtime";

// Every identity client, built once through the runtime so the API origin and
// credentials are applied the same way everywhere.
export const accounts = createClient(AccountsClient);
export const sessions = createClient(SessionsClient);
export const tokens = createClient(TokensClient);
export const oauth = createClient(OAuthClient);
export const billing = createClient(BillingClient);
export const billingAdmin = createClient(BillingAdminClient);
// For choosing which projects an app may use, on the consent page.
export const projects = createClient(ProjectsClient);
