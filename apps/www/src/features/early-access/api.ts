import { WaitlistClient } from "@contracts/identity/v1/client";
import { createClient } from "@overbuilt/runtime";

const waitlist = createClient(WaitlistClient);

/** Adds an address to the early-access list; joining twice is harmless. */
export async function joinWaitlist(email: string): Promise<void> {
  await waitlist.join({ entry: { email } });
}
