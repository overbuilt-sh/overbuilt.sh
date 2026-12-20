import { defineFeature } from "@overbuilt/runtime";
import { KeyIcon } from "@overbuilt/ui";
import { CreateTokenPage } from "./CreateTokenPage";
import { TokensPage } from "./TokensPage";
import "./tokens.css";

/* Personal API tokens with Cloudflare-style policies: list, create, revoke. */
export const apiTokens = defineFeature({
  id: "api-tokens",
  routes: [
    { path: "/tokens", component: TokensPage, title: "API tokens" },
    { path: "/tokens/new", component: CreateTokenPage, title: "Create API token" },
  ],
  nav: { label: "API tokens", icon: KeyIcon, section: "Developer", order: 30 },
});
