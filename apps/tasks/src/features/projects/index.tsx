import { Link, defineFeature, errorMessage, useQueryClient, useUser } from "@overbuilt/runtime";
import { PageBody, PageHeader } from "@overbuilt/shell";
import {
  ArchiveIcon,
  Button,
  ChevronRightIcon,
  ConfirmDialog,
  DropdownMenu,
  DropdownMenuItem,
  DropdownMenuSeparator,
  EmptyState,
  FolderIcon,
  LayersIcon,
  LogOutIcon,
  MoreHorizontalIcon,
  PencilIcon,
  PlusIcon,
  Skeleton,
  Switch,
  TrashIcon,
  UserPlusIcon,
  UsersIcon,
  toast,
} from "@overbuilt/ui";
import { useState } from "react";
import { LoadError, ProjectDot } from "../../components/atoms";
import { workspacesApi } from "../../api";
import type { Project, Workspace } from "../../lib/model";
import { TASKS_KEY, useProjects, useWorkspaces } from "../../lib/queries";
import { ProjectDialog } from "./ProjectDialog";
import { WorkspaceShareDialog } from "./ShareDialog";
import { WorkspaceDialog } from "./WorkspaceDialog";
import { ProjectPage } from "./ProjectPage";
import "./projects.css";

/*
 * Projects: the sidebar (projects outside any workspace, then workspaces,
 * each folding its projects) with open counts, each project's page (tasks,
 * activity, sharing), and a page of every project including archived ones.
 */

/** Which workspaces are folded in the sidebar, remembered on this device. */
function useFolded() {
  const KEY = "tasks.folded-workspaces";
  const [folded, setFolded] = useState<string[]>(() => {
    try {
      return JSON.parse(localStorage.getItem(KEY) ?? "[]") as string[];
    } catch {
      return [];
    }
  });
  const toggle = (id: string) =>
    setFolded((list) => {
      const next = list.includes(id) ? list.filter((x) => x !== id) : [...list, id];
      localStorage.setItem(KEY, JSON.stringify(next));
      return next;
    });
  return { isFolded: (id: string) => folded.includes(id), toggle };
}

function ProjectsSidebar() {
  const projects = useProjects();
  const workspaces = useWorkspaces();
  const [creating, setCreating] = useState<{ workspaceId?: string } | null>(null);
  const [creatingWorkspace, setCreatingWorkspace] = useState(false);
  const { isFolded, toggle } = useFolded();
  const list = (projects.data ?? []).filter((p) => !p.isInbox && !p.archived);
  const known = new Set((workspaces.data ?? []).map((w) => w.id));
  const topLevel = list.filter((p) => !p.workspaceId || !known.has(p.workspaceId));
  const loading = projects.isLoading || workspaces.isLoading;
  const empty = list.length === 0 && (workspaces.data ?? []).length === 0;
  return (
    <section className="proj-side" aria-labelledby="proj-side-heading">
      <div className="proj-side-head">
        <Link to="/projects" id="proj-side-heading" className="shell-nav-heading proj-side-title" exact>
          Projects
        </Link>
        <DropdownMenu
          align="end"
          label="Create"
          trigger={
            <Button variant="ghost" size="icon-sm" aria-label="New project or workspace" title="New">
              <PlusIcon />
            </Button>
          }
        >
          <DropdownMenuItem icon={<FolderIcon />} onSelect={() => setCreating({})}>
            New project
          </DropdownMenuItem>
          <DropdownMenuItem icon={<LayersIcon />} onSelect={() => setCreatingWorkspace(true)}>
            New workspace
          </DropdownMenuItem>
        </DropdownMenu>
      </div>
      {loading ? (
        <div className="proj-side-loading">
          <Skeleton height="1.25rem" />
          <Skeleton height="1.25rem" width="70%" />
        </div>
      ) : empty ? (
        <button type="button" className="proj-side-empty" onClick={() => setCreating({})}>
          <PlusIcon />
          Create your first project
        </button>
      ) : (
        <ul className="shell-nav proj-side-list">
          {/* Projects outside any workspace first, so nothing after a workspace looks like it's in it. */}
          {topLevel.map((p) => (
            <ProjectLink key={p.id} project={p} />
          ))}
          {(workspaces.data ?? []).map((w) => {
            const inside = list.filter((p) => p.workspaceId === w.id);
            const open = !isFolded(w.id);
            return (
              <li key={w.id} className="proj-ws">
                <div className="proj-ws-row">
                  <button type="button" className="proj-ws-toggle" aria-expanded={open} onClick={() => toggle(w.id)}>
                    <span className="proj-ws-tile" aria-hidden="true">
                      {w.name.trim().charAt(0).toUpperCase() || "W"}
                    </span>
                    <span className="proj-side-name">{w.name}</span>
                    {w.memberCount > 1 ? <UsersIcon className="proj-side-shared" aria-label="Shared" /> : null}
                    <ChevronRightIcon className="proj-ws-chevron" data-open={open || undefined} />
                  </button>
                  <span className="proj-ws-actions">
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={`New project in ${w.name}`}
                      title="New project here"
                      onClick={() => setCreating({ workspaceId: w.id })}
                    >
                      <PlusIcon />
                    </Button>
                    <WorkspaceMenu workspace={w} onNewProject={() => setCreating({ workspaceId: w.id })} />
                  </span>
                </div>
                {open && inside.length > 0 ? (
                  <ul className="proj-side-list proj-ws-projects">
                    {inside.map((p) => (
                      <ProjectLink key={p.id} project={p} />
                    ))}
                  </ul>
                ) : null}
              </li>
            );
          })}
        </ul>
      )}
      <ProjectDialog open={creating !== null} onOpenChange={(o) => !o && setCreating(null)} workspaceId={creating?.workspaceId} />
      <WorkspaceDialog open={creatingWorkspace} onOpenChange={setCreatingWorkspace} />
    </section>
  );
}

function ProjectLink({ project: p }: { project: Project }) {
  return (
    <li>
      <Link to={`/projects/${p.id}`} className="shell-nav-link proj-side-link">
        <ProjectDot color={p.color} />
        <span className="proj-side-name">{p.name}</span>
        {p.memberCount > 1 && !p.workspaceId ? <UsersIcon className="proj-side-shared" aria-label="Shared" /> : null}
        {p.openTaskCount > 0 ? <span className="proj-side-count">{p.openTaskCount}</span> : null}
      </Link>
    </li>
  );
}

/** A workspace's actions: add a project, share, rename, and delete or leave. */
function WorkspaceMenu({ workspace, onNewProject }: { workspace: Workspace; onNewProject: () => void }) {
  const me = useUser();
  const queryClient = useQueryClient();
  const [dialog, setDialog] = useState<"share" | "rename" | "delete" | "leave" | null>(null);
  const owner = workspace.role === "owner";
  const confirm = async () => {
    try {
      if (dialog === "delete") await workspacesApi.deleteWorkspace({ id: workspace.id });
      else await workspacesApi.removeWorkspaceMember({ id: workspace.id, userId: me.id });
    } catch (e) {
      toast.error(dialog === "delete" ? "Couldn't delete the workspace" : "Couldn't leave the workspace", errorMessage(e));
      throw e;
    }
    toast(dialog === "delete" ? `Deleted ${workspace.name}` : `You left ${workspace.name}`);
    void queryClient.invalidate(TASKS_KEY);
  };
  return (
    <>
      <DropdownMenu
        align="end"
        label={`${workspace.name} actions`}
        className="proj-ws-menu"
        trigger={
          <Button variant="ghost" size="icon-sm" aria-label={`${workspace.name} actions`}>
            <MoreHorizontalIcon />
          </Button>
        }
      >
        <DropdownMenuItem icon={<PlusIcon />} onSelect={onNewProject}>
          New project here
        </DropdownMenuItem>
        <DropdownMenuItem icon={<UserPlusIcon />} onSelect={() => setDialog("share")}>
          Share
        </DropdownMenuItem>
        {owner ? (
          <DropdownMenuItem icon={<PencilIcon />} onSelect={() => setDialog("rename")}>
            Rename
          </DropdownMenuItem>
        ) : null}
        <DropdownMenuSeparator />
        {owner ? (
          <DropdownMenuItem icon={<TrashIcon />} variant="destructive" onSelect={() => setDialog("delete")}>
            Delete workspace
          </DropdownMenuItem>
        ) : (
          <DropdownMenuItem icon={<LogOutIcon />} variant="destructive" onSelect={() => setDialog("leave")}>
            Leave workspace
          </DropdownMenuItem>
        )}
      </DropdownMenu>
      <WorkspaceShareDialog open={dialog === "share"} onOpenChange={(o) => !o && setDialog(null)} workspace={workspace} />
      <WorkspaceDialog open={dialog === "rename"} onOpenChange={(o) => !o && setDialog(null)} workspace={workspace} />
      <ConfirmDialog
        open={dialog === "delete" || dialog === "leave"}
        onOpenChange={(o) => !o && setDialog(null)}
        title={dialog === "delete" ? `Delete “${workspace.name}”?` : `Leave “${workspace.name}”?`}
        description={
          dialog === "delete"
            ? "Its projects aren't deleted: they move out of the workspace. Its members lose access to them, unless a project was shared with them directly."
            : "You'll lose access to its projects, unless one was shared with you directly. The owner can invite you again."
        }
        confirmLabel={dialog === "delete" ? "Delete workspace" : "Leave workspace"}
        onConfirm={confirm}
      />
    </>
  );
}

function ProjectsPage() {
  const [showArchived, setShowArchived] = useState(false);
  const [creating, setCreating] = useState(false);
  const projects = useProjects({ includeArchived: true });
  const list = (projects.data ?? []).filter((p) => !p.isInbox && (showArchived || !p.archived));
  const archivedCount = (projects.data ?? []).filter((p) => p.archived).length;
  return (
    <>
      <PageHeader
        title="Projects"
        description="Lists of tasks you keep to yourself or share with others."
        actions={
          <Button size="sm" onClick={() => setCreating(true)}>
            <PlusIcon />
            New project
          </Button>
        }
      />
      <PageBody>
      {archivedCount > 0 ? <Switch label={`Show archived (${archivedCount})`} checked={showArchived} onCheckedChange={setShowArchived} /> : null}
      {projects.isLoading ? (
        <div className="proj-grid">
          {Array.from({ length: 3 }, (_, i) => (
            <Skeleton key={i} height="6rem" />
          ))}
        </div>
      ) : projects.isError ? (
        <LoadError error={projects.error} retry={() => void projects.refetch()} what="projects" />
      ) : list.length === 0 ? (
        <EmptyState
          icon={<FolderIcon />}
          title="No projects yet"
          description="Group related tasks, and share them with the people you work with."
          action={
            <Button onClick={() => setCreating(true)}>
              <PlusIcon />
              New project
            </Button>
          }
        />
      ) : (
        <ul className="proj-grid">
          {list.map((p) => (
            <li key={p.id}>
              <Link to={`/projects/${p.id}`} className="proj-card" data-archived={p.archived || undefined}>
                <span className="proj-card-head">
                  <ProjectDot color={p.color} />
                  <span className="proj-card-name">{p.name}</span>
                  {p.archived ? <ArchiveIcon className="proj-card-archived" aria-label="Archived" /> : null}
                </span>
                {p.description ? <span className="proj-card-description">{p.description}</span> : null}
                <span className="proj-card-meta">
                  <span>
                    {p.openTaskCount} open task{p.openTaskCount === 1 ? "" : "s"}
                  </span>
                  <span>
                    <UsersIcon />
                    {p.memberCount === 1 ? "Just you" : `${p.memberCount} members`}
                  </span>
                  {p.role === "member" ? <span>Shared with you</span> : null}
                </span>
              </Link>
            </li>
          ))}
        </ul>
      )}
      </PageBody>
      <ProjectDialog open={creating} onOpenChange={setCreating} />
    </>
  );
}

export const projects = defineFeature({
  id: "projects",
  routes: [
    { path: "/projects", component: ProjectsPage, title: "Projects" },
    { path: "/projects/:id", component: ProjectPage, title: "Project" },
  ],
  slots: { sidebar: ProjectsSidebar },
});
