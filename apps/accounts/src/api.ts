import { AccountsClient, SessionsClient, TokensClient } from "@contracts/identity/v1/client";
import { createClient } from "@overbuilt/runtime";

// Every identity client, built once through the runtime so the API origin and
// credentials are applied the same way everywhere.
export const accounts = createClient(AccountsClient);
export const sessions = createClient(SessionsClient);
export const tokens = createClient(TokensClient);
