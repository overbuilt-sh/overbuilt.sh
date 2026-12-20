import { AccountsClient, SessionsClient } from "@contracts/identity/v1/client";
import type { Me } from "@contracts/identity/v1/types";
import { createContext, useCallback, useContext, useEffect, useMemo, type ReactNode } from "react";
import { createClient, errorStatus, onUnauthorized } from "./api";
import { useQuery, useQueryClient } from "./query";

/*
 * Who is signed in, from identity's GET /me with the ob_session cookie. A 401
 * means signed out (not an error). Any API answering 401 later, for example
 * after the session was revoked from another device, signs this tab out too.
 */

export type SessionUser = Me;

export type SessionStatus = "loading" | "authenticated" | "anonymous" | "error";

export interface Session {
  status: SessionStatus;
  user: SessionUser | null;
  /** Set when /me failed for a reason other than being signed out (network, 5xx). */
  error: unknown;
  /** Re-reads /me. */
  refresh: () => Promise<void>;
  /** Records the user a sign-in route returned, so the app updates without another request. */
  setUser: (user: SessionUser | null) => void;
  /** Ends this session on the server and forgets every cached query. */
  signOut: () => Promise<void>;
}

export const SESSION_KEY = ["identity", "me"] as const;

const SessionContext = createContext<Session | null>(null);

export function SessionProvider({ children }: { children: ReactNode }) {
  const queryClient = useQueryClient();
  const accounts = useMemo(() => createClient(AccountsClient), []);
  const sessions = useMemo(() => createClient(SessionsClient), []);

  const me = useQuery<SessionUser | null>(
    SESSION_KEY,
    async () => {
      try {
        return await accounts.me({});
      } catch (error) {
        if (errorStatus(error) === 401) return null;
        throw error;
      }
    },
    { staleTime: 60_000 },
  );

  useEffect(
    () =>
      onUnauthorized(() => {
        if (queryClient.getData(SESSION_KEY)) {
          queryClient.clear();
          queryClient.setData(SESSION_KEY, null);
        }
      }),
    [queryClient],
  );

  const setUser = useCallback(
    (user: SessionUser | null) => {
      const previous = queryClient.getData<SessionUser | null>(SESSION_KEY);
      // A different account (or none) must never see the previous one's cached data.
      if (previous?.id !== user?.id) queryClient.clear();
      queryClient.setData(SESSION_KEY, user);
    },
    [queryClient],
  );

  const signOut = useCallback(async () => {
    try {
      await sessions.signOut({});
    } finally {
      queryClient.clear();
      queryClient.setData(SESSION_KEY, null);
    }
  }, [queryClient, sessions]);

  const refresh = useCallback(async () => {
    await me.refetch();
  }, [me.refetch]);

  const value = useMemo<Session>(() => {
    let status: SessionStatus;
    if (me.status === "success") status = me.data ? "authenticated" : "anonymous";
    else if (me.status === "error") status = "error";
    else status = "loading";
    return { status, user: me.data ?? null, error: me.error, refresh, setUser, signOut };
  }, [me.status, me.data, me.error, refresh, setUser, signOut]);

  return <SessionContext.Provider value={value}>{children}</SessionContext.Provider>;
}

export function useSession(): Session {
  const session = useContext(SessionContext);
  if (!session) throw new Error("useSession needs a <SessionProvider> (createApp adds one)");
  return session;
}

/** The signed-in user, for components that only render behind auth: "required". */
export function useUser(): SessionUser {
  const { user } = useSession();
  if (!user) throw new Error("useUser called while signed out; mount the component on a route with auth: \"required\"");
  return user;
}
