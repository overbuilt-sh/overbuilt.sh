import type { AuthorizationRequest, Permission } from "@contracts/identity/v1/types";
import type { Project } from "@contracts/tasks/v1/types";
import { defineFeature, errorMessage, errorStatus, useQuery, useSearchParams, useUser } from "@overbuilt/runtime";
import { Alert, AlertCircleIcon, Button, Checkbox, ClockIcon, ShieldIcon, Skeleton, Switch, buttonProps } from "@overbuilt/ui";
import { useMemo, useState, type CSSProperties } from "react";
import { oauth, projects as projectsApi, tokens } from "../../api";
import { AuthCard } from "../../components/page";
import { groupPermissions } from "../api-tokens/policy";
import { consentProblem, initialPermissions, narrowed, toPolicies, type ProjectScope } from "./consent";
import "./consent.css";

/*
 * Where identity's OAuth authorize endpoint sends the browser: an app (such as
 * an MCP client) asks to act for the user. They see who's asking and where
 * they'll be sent back to, choose what to allow, and approve or deny. Either
 * way the browser goes back to the app with the answer.
 */

function ConsentPage() {
  const params = useSearchParams();
  const id = params.get("request") ?? "";
  const request = useQuery(["identity", "oauth-request", id], () => oauth.getAuthorization({ id }), { enabled: Boolean(id) });
  const catalog = useQuery(["identity", "permissions"], () => tokens.listPermissions({}), { staleTime: 5 * 60_000 });

  if (!id || errorStatus(request.error) === 404) {
    return (
      <AuthCard
        icon={<ClockIcon />}
        tone="destructive"
        title="This request has expired"
        description="It was already answered, or it waited too long. Go back to the app and connect again."
      />
    );
  }
  if (request.isError || catalog.isError) {
    return (
      <AuthCard icon={<AlertCircleIcon />} tone="destructive" title="Couldn't load the request">
        <Alert variant="destructive">{errorMessage(request.error ?? catalog.error)}</Alert>
      </AuthCard>
    );
  }
  if (!request.data || !catalog.data) {
    return (
      <AuthCard icon={<ShieldIcon />} title="Loading…">
        <div style={{ display: "grid", gap: "0.75rem" }}>
          <Skeleton width="70%" />
          <Skeleton height="5rem" />
          <Skeleton height="2.25rem" />
        </div>
      </AuthCard>
    );
  }
  return <Consent request={request.data} catalog={catalog.data.permissions ?? []} />;
}

function Consent({ request, catalog }: { request: AuthorizationRequest; catalog: Permission[] }) {
  const user = useUser();
  const appName = request.client?.name ?? "An app";
  const catalogIds = useMemo(() => catalog.map((p) => p.id ?? ""), [catalog]);
  const [permissions, setPermissions] = useState(() => initialPermissions(request.requestedPermissions, catalogIds));
  const [scope, setScope] = useState<ProjectScope>({ kind: "all" });
  const [busy, setBusy] = useState<"approve" | "deny" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tried, setTried] = useState(false);
  const wantsTasks = permissions.some((p) => p.startsWith("tasks."));
  const problem = consentProblem(permissions, scope);

  // Only what this app could plausibly use: the services it asked about, or everything.
  const requestedServices = new Set((request.requestedPermissions ?? []).map((p) => p.split(".")[0]));
  const groups = groupPermissions(catalog).filter((g) => requestedServices.size === 0 || requestedServices.has(g.service));

  const answer = async (kind: "approve" | "deny") => {
    if (kind === "approve" && problem) {
      setTried(true);
      return;
    }
    setBusy(kind);
    setError(null);
    try {
      const result =
        kind === "approve"
          ? await oauth.approveAuthorization({ id: request.id ?? "", policies: toPolicies(permissions, scope) })
          : await oauth.denyAuthorization({ id: request.id ?? "" });
      window.location.assign(result.redirectTo ?? "/");
    } catch (err) {
      setError(errorMessage(err));
      setBusy(null);
    }
  };

  const toggle = (id: string, on: boolean) => setPermissions((list) => (on ? [...list, id] : list.filter((p) => p !== id)));

  // Full access: every permission shown here, in every project, with the
  // choices folded away. All projects matters: creating a project needs
  // access to all of them. It starts on when the app asked for everything.
  const available = groups.flatMap((g) => g.permissions.map((p) => p.id ?? ""));
  const [full, setFull] = useState(() => available.length > 0 && available.every((id) => permissions.includes(id)));
  const setFullAccess = (on: boolean) => {
    setFull(on);
    if (on) {
      setPermissions(available);
      setScope({ kind: "all" });
    }
  };

  return (
    <AuthCard
      icon={<span className="consent-app-mark" aria-hidden="true">{appName.trim().charAt(0).toUpperCase()}</span>}
      title={<>Allow <span className="consent-app-name">{appName}</span> to use your account?</>}
      description={
        <>
          Signed in as <strong>{user.email}</strong>. After you answer, you'll go back to <code className="consent-host">{request.redirectHost}</code>.
        </>
      }
    >
      <div className="consent">
        <section aria-labelledby="consent-permissions">
          <h2 id="consent-permissions" className="consent-heading">
            It will be able to
          </h2>
          <div className="consent-full">
            <Switch
              label="Full access"
              description={
                full
                  ? "Everything you can do in your projects, tasks and comments, including creating projects."
                  : "Only what's ticked below."
              }
              checked={full}
              onCheckedChange={setFullAccess}
            />
          </div>
          {full ? null : groups.map((group) => (
            <div key={group.service} className="consent-group" role="group" aria-label={group.label}>
              {group.permissions.map((p) => (
                <Checkbox
                  key={p.id}
                  label={p.name}
                  description={p.description}
                  checked={permissions.includes(p.id ?? "")}
                  onChange={(e) => toggle(p.id ?? "", e.currentTarget.checked)}
                />
              ))}
            </div>
          ))}
          {narrowed(request.requestedPermissions, permissions) ? (
            <p className="consent-note">You're allowing less than {appName} asked for. Some of its features may not work.</p>
          ) : null}
        </section>

        {wantsTasks && !full ? <ProjectChoice scope={scope} onChange={setScope} /> : null}

        {tried && problem ? (
          <p className="ob-field-error" role="alert">
            {problem}
          </p>
        ) : null}
        {error ? <Alert variant="destructive">{error}</Alert> : null}

        <div className="consent-actions">
          <Button variant="outline" onClick={() => void answer("deny")} loading={busy === "deny"} disabled={busy !== null}>
            Deny
          </Button>
          <Button onClick={() => void answer("approve")} loading={busy === "approve"} disabled={busy !== null}>
            Allow access
          </Button>
        </div>
        <p className="consent-footnote">
          Only allow apps you trust. You can disconnect it any time under{" "}
          <a href="/connections" {...buttonProps({ variant: "link", size: "sm" })} style={{ padding: 0, height: "auto" }}>
            Connected apps
          </a>
          .
        </p>
      </div>
    </AuthCard>
  );
}

function ProjectChoice({ scope, onChange }: { scope: ProjectScope; onChange: (scope: ProjectScope) => void }) {
  const list = useQuery(["tasks", "projects", "for-consent"], () => projectsApi.listProjects({}));
  const available: Project[] = (list.data?.projects ?? []).filter((p) => !p.archived);
  const chosen = scope.kind === "some" ? scope.projects : [];
  const toggle = (id: string, on: boolean) => onChange({ kind: "some", projects: on ? [...chosen, id] : chosen.filter((p) => p !== id) });

  return (
    <section aria-labelledby="consent-projects">
      <h2 id="consent-projects" className="consent-heading">
        Where
      </h2>
      <div className="consent-scope" role="radiogroup" aria-labelledby="consent-projects">
        <label className="consent-scope-option">
          <input type="radio" name="consent-scope" checked={scope.kind === "all"} onChange={() => onChange({ kind: "all" })} />
          <span>
            <strong>All projects</strong>
            <span>Including ones you create or join later.</span>
          </span>
        </label>
        <label className="consent-scope-option">
          <input type="radio" name="consent-scope" checked={scope.kind === "some"} onChange={() => onChange({ kind: "some", projects: chosen })} />
          <span>
            <strong>Only the projects I choose</strong>
            <span>It won't see anything else.</span>
          </span>
        </label>
      </div>
      {scope.kind === "some" ? (
        <p className="consent-note">It won't be able to create projects, since that needs all of them.</p>
      ) : null}
      {scope.kind === "some" ? (
        <div className="consent-projects">
          {list.isLoading ? (
            <Skeleton height="4rem" />
          ) : list.isError ? (
            <p className="consent-note">Couldn't load your projects: {errorMessage(list.error)}</p>
          ) : available.length === 0 ? (
            <p className="consent-note">You have no projects yet.</p>
          ) : (
            available.map((p) => (
              <Checkbox
                key={p.id}
                label={
                  <span className="consent-project">
                    <span
                      className="consent-dot"
                      data-color={p.color}
                      style={/^#[0-9a-f]{6}$/i.test(p.color ?? "") ? ({ "--project-color": p.color } as CSSProperties) : undefined}
                      aria-hidden="true"
                    />
                    {p.name}
                  </span>
                }
                checked={chosen.includes(p.id ?? "")}
                onChange={(e) => toggle(p.id ?? "", e.currentTarget.checked)}
              />
            ))
          )}
        </div>
      ) : null}
    </section>
  );
}

export const oauthConsent = defineFeature({
  id: "oauth-consent",
  layout: "auth",
  routes: [{ path: "/oauth/consent", component: ConsentPage, title: "Connect an app" }],
});
