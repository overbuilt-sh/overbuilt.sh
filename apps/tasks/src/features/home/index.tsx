import { Link, defineFeature, errorMessage, formatRelative, navigate, useUser } from "@overbuilt/runtime";
import { BellIcon, Button, CheckCircleIcon, HomeIcon, Skeleton, UserPlusIcon, toast } from "@overbuilt/ui";
import { PageHeader } from "@overbuilt/shell";
import { useMemo } from "react";
import { projectsApi, workspacesApi } from "../../api";
import { LoadError } from "../../components/atoms";
import { QuickAdd } from "../../components/QuickAdd";
import { TaskList, TaskListSkeleton } from "../../components/TaskList";
import { TaskListBody } from "../../components/TaskSheet";
import { useProjectLookup } from "../../components/views";
import { parseISODate } from "../../lib/dates";
import { REASON_LABELS, extraReasons, groupAttention } from "../../lib/grouping";
import type { AttentionItem, Invitation } from "../../lib/model";
import { useAttention, useFirstSteps, useTasksMutation, useToday, useWorkspaceInvitations } from "../../lib/queries";
import { FirstSteps } from "../first-steps/FirstSteps";
import "./home.css";

/*
 * Home: what needs you now, and why. The server decides what's in the list
 * (overdue, due today, reminders, newly assigned, commented on, urgent, due
 * soon; snoozed tasks wait); this page files each task under its most
 * pressing reason.
 */

function greeting(now: Date): string {
  const hour = now.getHours();
  if (hour < 5) return "Good evening";
  if (hour < 12) return "Good morning";
  if (hour < 18) return "Good afternoon";
  return "Good evening";
}

function HomePage() {
  const user = useUser();
  const today = useToday();
  const attention = useAttention();
  const steps = useFirstSteps();
  const workspaceInvitations = useWorkspaceInvitations();
  // An invitation comes first: joining a project changes which steps are left.
  const invited = (attention.data?.invitations.length ?? 0) + (workspaceInvitations.data?.length ?? 0) > 0;
  const starting = !invited && steps.data?.closed === false;
  const projectOf = useProjectLookup();
  const firstName = (user.displayName || "").split(/\s+/)[0];
  const sections = useMemo(() => groupAttention(attention.data?.items ?? []), [attention.data]);
  const byTask = useMemo(() => new Map((attention.data?.items ?? []).map((i) => [i.task.id, i])), [attention.data]);
  const date = parseISODate(today).toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric" });
  const counts = summarize(attention.data?.items ?? []);
  const unread = attention.data?.unread ?? 0;

  return (
    <>
      <PageHeader
        title={`${greeting(new Date())}${firstName ? `, ${firstName}` : ""}`}
        description={`${date} · ${attention.data ? summaryLine(counts, attention.data.items.length) : ""}`}
        actions={
          <Link to="/notifications" className="ob-button home-notif" data-variant="outline" data-size="sm">
            <BellIcon />
            Notifications
            {unread > 0 ? (
              <span className="home-notif-badge" aria-label={`${unread} unread`}>
                {unread}
              </span>
            ) : null}
          </Link>
        }
      />

      <TaskListBody top={<QuickAdd placeholder="Add a task to your inbox" variant="row" />}>
      <Invitations projectInvitations={attention.data?.invitations ?? []} />
      {starting && attention.data ? <FirstSteps /> : null}

      {attention.isLoading || steps.isLoading ? (
        <div className="home-loading">
          <Skeleton width="8rem" height="0.875rem" />
          <TaskListSkeleton rows={4} />
        </div>
      ) : attention.isError ? (
        <LoadError error={attention.error} retry={() => void attention.refetch()} what="what needs your attention" />
      ) : sections.length === 0 ? starting || invited ? null : (
        <div className="home-clear">
          <CheckCircleIcon />
          <h2>You're all caught up</h2>
          <p>Nothing is overdue, due soon or waiting on you. New assignments, comments and reminders will show up here.</p>
          <div className="home-clear-links">
            <Link to="/inbox" className="ob-button" data-variant="outline" data-size="sm">
              Open your inbox
            </Link>
            <Link to="/upcoming" className="ob-button" data-variant="outline" data-size="sm">
              See what's coming up
            </Link>
          </div>
        </div>
      ) : (
        <div className="home-sections">
          {sections.map((section) => (
            <TaskList
              key={section.id}
              sections={[
                {
                  id: section.id,
                  label: section.label,
                  tasks: section.items.map((i) => i.task),
                  ...(section.tone ? { tone: section.tone } : {}),
                  ...(section.id === "today" ? { hideDue: true } : {}),
                },
              ]}
              projectOf={projectOf}
              chipsFor={(task) => {
                const item = byTask.get(task.id);
                return item ? extraReasons(item, section.id).map((r) => (
                  <span key={r} className="home-reason" data-reason={r}>
                    {REASON_LABELS[r]}
                  </span>
                )) : null;
              }}
            />
          ))}
        </div>
      )}
      </TaskListBody>
    </>
  );
}

function summarize(items: AttentionItem[]) {
  const has = (r: string) => items.filter((i) => (i.reasons as string[]).includes(r)).length;
  return { overdue: has("overdue"), today: has("due_today") };
}

function summaryLine(counts: { overdue: number; today: number }, total: number): string {
  if (total === 0) return "Nothing needs you right now.";
  const parts: string[] = [];
  if (counts.overdue) parts.push(`${counts.overdue} overdue`);
  if (counts.today) parts.push(`${counts.today} due today`);
  const rest = `${total} task${total === 1 ? "" : "s"} need${total === 1 ? "s" : ""} your attention`;
  return parts.length ? `${rest}: ${parts.join(", ")}.` : `${rest}.`;
}

function Invitations({ projectInvitations }: { projectInvitations: Invitation[] }) {
  const workspaceInvitations = useWorkspaceInvitations();
  const invitations = [...(workspaceInvitations.data ?? []), ...projectInvitations];
  if (invitations.length === 0) return null;
  return (
    <section className="home-invites" aria-labelledby="invites-heading">
      <h2 id="invites-heading" className="tk-section-title">
        Invitations
        <span className="tk-section-count">{invitations.length}</span>
      </h2>
      <ul>
        {invitations.map((inv) => (
          <InvitationCard key={inv.id} invitation={inv} />
        ))}
      </ul>
    </section>
  );
}

/** Accepts an invitation. Returns the project to open: a workspace's first, if it has any. */
async function join({ id, kind }: Invitation): Promise<string | undefined> {
  if (kind !== "workspace") return (await projectsApi.acceptInvitation({ id })).id;
  const workspace = await workspacesApi.acceptWorkspaceInvitation({ id });
  // They're in either way, so not finding a project isn't a failure to join.
  const list = await projectsApi.listProjects({}).catch(() => null);
  return list?.projects?.find((project) => project.workspaceId === workspace.id)?.id;
}

function InvitationCard({ invitation }: { invitation: Invitation }) {
  const workspace = invitation.kind === "workspace";
  const accept = useTasksMutation(() => join(invitation), {
    onSuccess: (projectId) => {
      toast.success(`You joined ${invitation.projectName}`);
      if (projectId) navigate(`/projects/${projectId}`);
    },
    onError: (e) => toast.error("Couldn't accept the invitation", errorMessage(e)),
  });
  const decline = useTasksMutation(() => (workspace ? workspacesApi.declineWorkspaceInvitation({ id: invitation.id }) : projectsApi.declineInvitation({ id: invitation.id })), {
    onSuccess: () => toast("Invitation declined"),
    onError: (e) => toast.error("Couldn't decline the invitation", errorMessage(e)),
  });
  return (
    <li className="home-invite">
      <span className="home-invite-icon">
        <UserPlusIcon />
      </span>
      <div className="home-invite-text">
        <p>
          <strong>{invitation.invitedBy.name}</strong> invited you to {workspace ? "the workspace " : null}
          <strong>{invitation.projectName}</strong>
          {workspace ? " and its projects" : null}
        </p>
        <p className="tk-quiet">{formatRelative(invitation.createdAt)}</p>
      </div>
      <div className="home-invite-actions">
        <Button variant="outline" size="sm" onClick={() => decline.mutate()} loading={decline.isPending} disabled={accept.isPending}>
          Decline
        </Button>
        <Button size="sm" onClick={() => accept.mutate()} loading={accept.isPending} disabled={decline.isPending}>
          Accept
        </Button>
      </div>
    </li>
  );
}

export const home = defineFeature({
  id: "home",
  routes: [{ path: "/", component: HomePage, title: "Home" }],
  nav: { label: "Home", icon: HomeIcon, order: 0 },
});
