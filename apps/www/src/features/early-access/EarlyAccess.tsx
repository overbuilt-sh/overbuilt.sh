import { useState, type FormEvent } from "react";
import { describeWait, load, save, waitFor, withAttempt, withJoined } from "./limit";

export const EARLY_ACCESS_ID = "early-access";

type Status =
  | { kind: "idle" }
  | { kind: "sending" }
  | { kind: "joined"; email: string }
  | { kind: "error"; message: string };

/** A plain check, so obvious typos are caught before sending; the server has the final say. */
export function looksLikeEmail(value: string): boolean {
  return /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/.test(value.trim());
}

function storage(): Storage | undefined {
  try {
    return window.localStorage;
  } catch {
    return undefined;
  }
}

/**
 * Asks for an email to hear first about what we build next. `join` sends it.
 * One browser gets a few tries every few minutes, and remembers that it joined.
 */
export function EarlyAccess({ join }: { join: (email: string) => Promise<void> }) {
  const [email, setEmail] = useState("");
  const [status, setStatus] = useState<Status>(() => {
    const joined = load(storage()).joined;
    return joined ? { kind: "joined", email: joined } : { kind: "idle" };
  });

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (status.kind === "sending") return;
    const address = email.trim().toLowerCase();
    if (!looksLikeEmail(address)) {
      setStatus({ kind: "error", message: "That doesn't look like an email address." });
      return;
    }
    const store = storage();
    const now = Date.now();
    let record = load(store);
    if (record.joined === address) {
      setStatus({ kind: "joined", email: address });
      return;
    }
    const wait = waitFor(record, now);
    if (wait > 0) {
      setStatus({ kind: "error", message: `That's a few tries already. Please try again in ${describeWait(wait)}.` });
      return;
    }
    record = withAttempt(record, now);
    save(store, record);
    setStatus({ kind: "sending" });
    try {
      await join(address);
      save(store, withJoined(record, address));
      setStatus({ kind: "joined", email: address });
    } catch {
      setStatus({ kind: "error", message: "Couldn't add you just now. Please try again." });
    }
  };

  return (
    <section className="www-column www-early" id={EARLY_ACCESS_ID} aria-labelledby="early-title">
      <h2 id="early-title">There's more on the bench.</h2>
      <p>We're building the next thing now, just as unreasonably. Leave your email and you'll get in first.</p>
      {status.kind === "joined" ? (
        <p className="www-early-done" role="status">
          <span aria-hidden="true">✓</span> You're on the list. We'll write to <strong>{status.email}</strong>, rarely.
        </p>
      ) : (
        <form className="www-early-form" onSubmit={submit} noValidate>
          <label htmlFor="early-email" className="www-visually-hidden">
            Email
          </label>
          <input
            id="early-email"
            type="email"
            inputMode="email"
            autoComplete="email"
            placeholder="you@example.com"
            maxLength={254}
            value={email}
            onChange={(e) => {
              setEmail(e.target.value);
              if (status.kind === "error") setStatus({ kind: "idle" });
            }}
            aria-invalid={status.kind === "error"}
            aria-describedby={status.kind === "error" ? "early-error" : undefined}
            required
          />
          <button type="submit" disabled={status.kind === "sending"}>
            {status.kind === "sending" ? "Adding…" : "Get early access"}
          </button>
        </form>
      )}
      {status.kind === "error" ? (
        <p id="early-error" className="www-early-error" role="alert">
          {status.message}
        </p>
      ) : null}
      <p className="www-early-note">No newsletter.</p>
    </section>
  );
}
