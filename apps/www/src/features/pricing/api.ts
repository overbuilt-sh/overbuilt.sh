import { BillingClient } from "@contracts/identity/v1/client";
import type { Plan } from "@contracts/identity/v1/types";
import { createClient } from "@overbuilt/runtime";

const billing = createClient(BillingClient);

/** What's for sale now, cheapest plan first. */
export async function loadPlans(): Promise<Plan[]> {
  return (await billing.listPlans({})).plans ?? [];
}
