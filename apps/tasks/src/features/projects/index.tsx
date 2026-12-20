import { Link, defineFeature } from "@overbuilt/runtime";
import { PageHeader } from "@overbuilt/shell";
import { ArchiveIcon, Button, EmptyState, FolderIcon, PlusIcon, Skeleton, Switch, UsersIcon } from "@overbuilt/ui";
import { useState } from "react";
import { LoadError, ProjectDot } from "../../components/atoms";
import { useProjects } from "../../lib/queries";
import { ProjectDialog } from "./ProjectDialog";
import { ProjectPage } from "./ProjectPage";
import "./projects.css";

/*
 * Projects: the sidebar list with open counts, each project's page (tasks,
 * activity, sharing), and a page of every project including archived ones.
 */

function ProjectsSidebar() {
  const projects = useProjects();
  const [creating, setCreating] = useState(false);
  const list = (projects.data ?? []).filter((p) => !p.isInbox && !p.archived);
  return (
    <section className="proj-side" aria-labelledby="proj-side-heading">
      <div className="proj-side-head">
        <Link to="/projects" id="proj-side-heading" className="shell-nav-heading proj-side-title" exact>
          Projects
        </Link>
        <Button variant="ghost" size="icon-sm" aria-label="New project" title="New project" onClick={() => setCreating(true)}>
          <PlusIcon />
        </Button>
      </div>
      {projects.isLoading ? (
        <div className="proj-side-loading">
          <Skeleton height="1.25rem" />
          <Skeleton height="1.25rem" width="70%" />
        </div>
      ) : list.length === 0 ? (
        <button type="button" className="proj-side-empty" onClick={() => setCreating(true)}>
          <PlusIcon />
          Create your first project
        </button>
      ) : (
        <ul className="shell-nav proj-side-list">
          {list.map((p) => (
            <li key={p.id}>
              <Link to={`/projects/${p.id}`} className="shell-nav-link proj-side-link">
                <ProjectDot color={p.color} />
                <span className="proj-side-name">{p.name}</span>
                {p.memberCount > 1 ? <UsersIcon className="proj-side-shared" aria-label="Shared" /> : null}
                {p.openTaskCount > 0 ? <span className="proj-side-count">{p.openTaskCount}</span> : null}
              </Link>
            </li>
          ))}
        </ul>
      )}
      <ProjectDialog open={creating} onOpenChange={setCreating} />
    </section>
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
          <Button onClick={() => setCreating(true)}>
            <PlusIcon />
            New project
          </Button>
        }
      />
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
