import { Redirect, errorMessage, errorStatus, navigate, useQueryClient, useUser, type RouteProps } from "@overbuilt/runtime";
import {
  ActivityIcon,
  ArchiveIcon,
  Avatar,
  Button,
  ConfirmDialog,
  DropdownMenu,
  DropdownMenuItem,
  DropdownMenuSeparator,
  EmptyState,
  FolderIcon,
  LogOutIcon,
  MoreHorizontalIcon,
  PencilIcon,
  Skeleton,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
  TrashIcon,
  UserPlusIcon,
  toast,
} from "@overbuilt/ui";
import { useState } from "react";
import { projectsApi } from "../../api";
import { LoadError, ProjectDot } from "../../components/atoms";
import { ActivityList } from "../../components/TaskDetail";
import { TaskListSkeleton } from "../../components/TaskList";
import { ProjectTaskView } from "../../components/views";
import type { ProjectDetail } from "../../lib/model";
import { TASKS_KEY, useProject, useProjectActivity, useTasksMutation } from "../../lib/queries";
import { ProjectDialog } from "./ProjectDialog";
import { ShareDialog } from "./ShareDialog";

export function ProjectPage({ params }: RouteProps) {
  const id = params.id!;
  const detail = useProject(id);
  if (detail.isLoading) {
    return (
      <>
        <Skeleton width="16rem" height="2rem" />
        <Skeleton width="100%" height="2.75rem" />
        <TaskListSkeleton />
      </>
    );
  }
  if (detail.isError || !detail.data) {
    if (errorStatus(detail.error) === 404) {
      return (
        <EmptyState
          icon={<FolderIcon />}
          title="Project not found"
          description="It may have been deleted, or you're not a member."
          action={
            <Button variant="outline" onClick={() => navigate("/")}>
              Go home
            </Button>
          }
        />
      );
    }
    return <LoadError error={detail.error} retry={() => void detail.refetch()} what="the project" />;
  }
  if (detail.data.project.isInbox) return <Redirect to="/inbox" />;
  return <ProjectView detail={detail.data} />;
}

function ProjectView({ detail }: { detail: ProjectDetail }) {
  const { project, members } = detail;
  const [tab, setTab] = useState("tasks");
  const [editing, setEditing] = useState(false);
  const [sharing, setSharing] = useState(false);
  const [confirm, setConfirm] = useState<"delete" | "leave" | null>(null);
  const owner = project.role === "owner";
  const me = useUser();
  const queryClient = useQueryClient();
  const archive = useTasksMutation((archived: boolean) => projectsApi.updateProject({ id: project.id, archived }), {
    onSuccess: (_, archived) => toast.success(archived ? "Project archived" : "Project restored", archived ? "It's hidden from the sidebar. Find it under All projects." : undefined),
  });

  const leaveOrDelete = async () => {
    try {
      if (confirm === "delete") await projectsApi.deleteProject({ id: project.id });
      else await projectsApi.removeMember({ id: project.id, userId: me.id });
    } catch (e) {
      toast.error(confirm === "delete" ? "Couldn't delete the project" : "Couldn't leave the project", errorMessage(e));
      throw e;
    }
    navigate("/", { replace: true });
    toast(confirm === "delete" ? `Deleted ${project.name}` : `You left ${project.name}`);
    void queryClient.invalidate(TASKS_KEY);
  };

  return (
    <>
      <header className="page-header proj-header">
        <div style={{ minWidth: 0 }}>
          <h1 className="proj-title">
            <ProjectDot color={project.color} className="proj-title-dot" />
            <span>{project.name}</span>
            {project.archived ? <span className="proj-archived">Archived</span> : null}
          </h1>
          {project.description ? <p className="proj-description">{project.description}</p> : null}
        </div>
        <div className="page-header-actions">
          <button type="button" className="proj-members" onClick={() => setSharing(true)} aria-label={`${members.length} member${members.length === 1 ? "" : "s"}. Share`}>
            <span className="proj-avatars" aria-hidden="true">
              {members.slice(0, 4).map((m) => (
                <Avatar key={m.person.id} name={m.person.name} size="sm" />
              ))}
            </span>
            <span className="proj-members-label">
              <UserPlusIcon />
              Share
            </span>
          </button>
          <DropdownMenu
            align="end"
            label="Project actions"
            trigger={
              <Button variant="outline" size="icon" aria-label="Project actions">
                <MoreHorizontalIcon />
              </Button>
            }
          >
            {owner ? (
              <>
                <DropdownMenuItem icon={<PencilIcon />} onSelect={() => setEditing(true)}>
                  Edit project
                </DropdownMenuItem>
                <DropdownMenuItem icon={<ArchiveIcon />} onSelect={() => archive.mutate(!project.archived)}>
                  {project.archived ? "Restore from archive" : "Archive"}
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem icon={<TrashIcon />} variant="destructive" onSelect={() => setConfirm("delete")}>
                  Delete project
                </DropdownMenuItem>
              </>
            ) : (
              <DropdownMenuItem icon={<LogOutIcon />} variant="destructive" onSelect={() => setConfirm("leave")}>
                Leave project
              </DropdownMenuItem>
            )}
          </DropdownMenu>
        </div>
      </header>

      {project.archived ? (
        <div className="proj-archived-banner" role="status">
          <ArchiveIcon />
          <span>This project is archived. Its tasks stay as they are, but it's hidden from the sidebar.</span>
          {owner ? (
            <Button size="sm" variant="outline" onClick={() => archive.mutate(false)} loading={archive.isPending}>
              Restore
            </Button>
          ) : null}
        </div>
      ) : null}

      <Tabs value={tab} onValueChange={setTab} className="proj-tabs">
        <TabsList label="Project views">
          <TabsTrigger value="tasks">Tasks</TabsTrigger>
          <TabsTrigger value="activity">
            <ActivityIcon />
            Activity
          </TabsTrigger>
        </TabsList>
        <TabsContent value="tasks" className="proj-tab">
          <ProjectTaskView project={project} />
        </TabsContent>
        <TabsContent value="activity" className="proj-tab">
          <ProjectActivity projectId={project.id} />
        </TabsContent>
      </Tabs>

      <ProjectDialog open={editing} onOpenChange={setEditing} project={project} />
      <ShareDialog open={sharing} onOpenChange={setSharing} project={project} />
      <ConfirmDialog
        open={confirm !== null}
        onOpenChange={(o) => !o && setConfirm(null)}
        title={confirm === "delete" ? `Delete “${project.name}”?` : `Leave “${project.name}”?`}
        description={
          confirm === "delete"
            ? `Its ${project.openTaskCount} open task${project.openTaskCount === 1 ? "" : "s"}, completed tasks and comments are deleted for every member. This can't be undone.`
            : "You'll lose access to its tasks. The owner can invite you again."
        }
        confirmLabel={confirm === "delete" ? "Delete project" : "Leave project"}
        onConfirm={leaveOrDelete}
      />
    </>
  );
}

function ProjectActivity({ projectId }: { projectId: string }) {
  const activity = useProjectActivity(projectId);
  if (activity.isLoading) return <Skeleton height="6rem" />;
  if (activity.isError) return <LoadError error={activity.error} retry={() => void activity.refetch()} what="activity" />;
  return <ActivityList items={activity.data ?? []} />;
}
