import type { SessionInfo } from "@contracts/identity/v1/types";
import { defineFeature, errorMessage, formatDateTime, formatRelative, navigate, useQuery, useQueryClient, useSession } from "@overbuilt/runtime";
import {
  Alert,
  Badge,
  Button,
  Card,
  ConfirmDialog,
  EmptyState,
  LogOutIcon,
  MonitorIcon,
  Skeleton,
  SmartphoneIcon,
  TerminalIcon,
  toast,
} from "@overbuilt/ui";
import { useState } from "react";
import { sessions } from "../../api";
import { PageBody, PageHeader } from "../../components/page";
import { describeUserAgent } from "./user-agent";
import "./sessions.css";

const SESSIONS_KEY = ["identity", "sessions"];

function SessionsPage() {
  const session = useSession();
  const queryClient = useQueryClient();
  const list = useQuery(SESSIONS_KEY, () => sessions.listSessions({}));
  const [revoking, setRevoking] = useState<SessionInfo | null>(null);
  const [revokingOthers, setRevokingOthers] = useState(false);
  const [signingOut, setSigningOut] = useState(false);

  const items = [...(list.data?.sessions ?? [])].sort(
    (a, b) => Number(Boolean(b.current)) - Number(Boolean(a.current)) || (b.lastSeenAt ?? "").localeCompare(a.lastSeenAt ?? ""),
  );
  const others = items.filter((s) => !s.current);

  const revoke = async (target: SessionInfo) => {
    try {
      await sessions.revokeSession({ id: target.id ?? "" });
      await queryClient.invalidate(SESSIONS_KEY);
      toast.success("Session revoked", "That device has been signed out.");
    } catch (err) {
      toast.error("Couldn't revoke the session", errorMessage(err));
      throw err;
    }
  };

  const revokeOthers = async () => {
    const results = await Promise.allSettled(others.map((s) => sessions.revokeSession({ id: s.id ?? "" })));
    await queryClient.invalidate(SESSIONS_KEY);
    const failed = results.filter((r) => r.status === "rejected").length;
    if (failed > 0) {
      toast.error(`Couldn't sign out ${failed} of ${others.length} devices`, "Try again in a moment.");
      throw new Error("partial failure");
    }
    toast.success("Signed out everywhere else", `${others.length} ${others.length === 1 ? "device" : "devices"} signed out.`);
  };

  const signOut = async () => {
    setSigningOut(true);
    try {
      await session.signOut();
      navigate("/sign-in", { replace: true });
    } catch (err) {
      toast.error("Couldn't sign out", errorMessage(err));
      setSigningOut(false);
    }
  };

  return (
    <>
      <PageHeader
        title="Sessions"
        description="Browsers and devices signed in to your account. Revoke any you don't recognize."
        actions={
          others.length > 0 ? (
            <Button variant="outline" size="sm" onClick={() => setRevokingOthers(true)}>
              Sign out other devices
            </Button>
          ) : undefined
        }
      />
      <PageBody width="narrow">

      {list.isLoading ? (
        <Card>
          <ul className="sessions-list" aria-busy="true" aria-label="Loading sessions">
            {[0, 1, 2].map((i) => (
              <li key={i} className="sessions-item">
                <Skeleton width="2.5rem" height="2.5rem" radius="var(--radius)" />
                <div style={{ display: "grid", gap: "0.5rem", flex: 1 }}>
                  <Skeleton width="10rem" />
                  <Skeleton width="14rem" height="0.75rem" />
                </div>
              </li>
            ))}
          </ul>
        </Card>
      ) : list.isError ? (
        <Alert
          variant="destructive"
          title="Couldn't load your sessions"
          action={
            <Button size="sm" variant="outline" onClick={() => void list.refetch()}>
              Retry
            </Button>
          }
        >
          {errorMessage(list.error)}
        </Alert>
      ) : items.length === 0 ? (
        <EmptyState icon={<MonitorIcon />} title="No sessions" description="Sessions appear here when you sign in." />
      ) : (
        <Card>
          <ul className="sessions-list">
            {items.map((s) => {
              const device = describeUserAgent(s.userAgent);
              const Icon = !device.browser || device.browser === "curl" || device.browser === "Node.js" ? TerminalIcon : device.mobile ? SmartphoneIcon : MonitorIcon;
              return (
                <li key={s.id} className="sessions-item">
                  <span className="sessions-icon">
                    <Icon />
                  </span>
                  <div className="sessions-body">
                    <p className="sessions-title">
                      {device.label}
                      {s.current ? (
                        <Badge variant="success" dot>
                          This device
                        </Badge>
                      ) : null}
                    </p>
                    <p className="sessions-meta">
                      {s.current ? <span>Active now</span> : s.lastSeenAt ? <span title={formatDateTime(s.lastSeenAt)}>Last active {formatRelative(s.lastSeenAt)}</span> : null}
                      {s.createdAt ? <span>Signed in {formatDateTime(s.createdAt)}</span> : null}
                    </p>
                  </div>
                  {s.current ? (
                    <Button variant="outline" size="sm" onClick={() => void signOut()} loading={signingOut}>
                      <LogOutIcon />
                      Sign out
                    </Button>
                  ) : (
                    <Button variant="outline" size="sm" className="sessions-revoke" onClick={() => setRevoking(s)}>
                      Revoke
                    </Button>
                  )}
                </li>
              );
            })}
          </ul>
        </Card>
      )}

      <ConfirmDialog
        open={revoking !== null}
        onOpenChange={(open) => !open && setRevoking(null)}
        title="Revoke this session?"
        description={
          revoking
            ? `${describeUserAgent(revoking.userAgent).label}${revoking.lastSeenAt ? `, last active ${formatRelative(revoking.lastSeenAt)},` : ""} will be signed out right away.`
            : undefined
        }
        confirmLabel="Revoke"
        onConfirm={() => (revoking ? revoke(revoking) : undefined)}
      />
      <ConfirmDialog
        open={revokingOthers}
        onOpenChange={setRevokingOthers}
        title="Sign out other devices?"
        description={`${others.length} ${others.length === 1 ? "session" : "sessions"} will be signed out. You'll stay signed in here.`}
        confirmLabel="Sign out others"
        onConfirm={revokeOthers}
      />
      </PageBody>
    </>
  );
}

export const sessionsFeature = defineFeature({
  id: "sessions",
  routes: [{ path: "/sessions", component: SessionsPage }],
  nav: { label: "Sessions", icon: MonitorIcon, section: "Account", order: 20 },
});
