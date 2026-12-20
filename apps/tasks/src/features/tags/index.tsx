import { Link, defineFeature, useUser, type RouteProps } from "@overbuilt/runtime";
import { PageHeader } from "@overbuilt/shell";
import { ArrowLeftIcon, EmptyState, HashIcon, Skeleton, TagIcon } from "@overbuilt/ui";
import { useMemo } from "react";
import { LoadError } from "../../components/atoms";
import { QuickAdd } from "../../components/QuickAdd";
import { CompletedSection, TaskList, TaskListSkeleton } from "../../components/TaskList";
import { TaskSheet } from "../../components/TaskSheet";
import { ListToolbar, useListOptions, useProjectLookup } from "../../components/views";
import { groupTasks, sortCompleted } from "../../lib/grouping";
import { useTags, useTaskList, useToday } from "../../lib/queries";
import "./tags.css";

/* Tags cut across projects: a list of them with open counts, and each tag's tasks. */

function TagsPage() {
  const tags = useTags();
  const sorted = useMemo(() => [...(tags.data ?? [])].sort((a, b) => b.openCount - a.openCount || a.name.localeCompare(b.name)), [tags.data]);
  return (
    <>
      <PageHeader title="Tags" description="Labels that cut across projects. Add them to a task, or type #tag when you create one." />
      {tags.isLoading ? (
        <div className="tags-grid">
          {Array.from({ length: 6 }, (_, i) => (
            <Skeleton key={i} height="3.25rem" />
          ))}
        </div>
      ) : tags.isError ? (
        <LoadError error={tags.error} retry={() => void tags.refetch()} what="tags" />
      ) : sorted.length === 0 ? (
        <EmptyState icon={<TagIcon />} title="No tags yet" description="Type #design or #errands in a new task, or add tags from a task's details." />
      ) : (
        <ul className="tags-grid">
          {sorted.map((tag) => (
            <li key={tag.name}>
              <Link to={`/tags/${encodeURIComponent(tag.name)}`} className="tags-item">
                <HashIcon />
                <span className="tags-name">{tag.name}</span>
                <span className="tags-count">{tag.openCount} open</span>
              </Link>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function TagPage({ params }: RouteProps) {
  const tag = params.tag!;
  const me = useUser();
  const today = useToday();
  const options = useListOptions("due");
  const open = useTaskList({ tag, limit: 500 });
  const done = useTaskList({ tag, status: "done,cancelled", limit: 100 }, { enabled: options.showDone });
  const projectOf = useProjectLookup();
  const sections = useMemo(() => groupTasks(open.data ?? [], options.groupBy, today, me.id), [open.data, options.groupBy, today, me.id]);
  return (
    <>
      <Link to="/tags" className="tk-back">
        <ArrowLeftIcon />
        All tags
      </Link>
      <PageHeader title={<span className="tags-title">#{tag}</span>} description="Open tasks with this tag, across all your projects." />
      <QuickAdd placeholder={`Add a task tagged #${tag}`} defaults={{ tags: [tag] }} />
      <ListToolbar options={options} count={open.data?.length} />
      {open.isLoading ? (
        <TaskListSkeleton />
      ) : open.isError ? (
        <LoadError error={open.error} retry={() => void open.refetch()} what="tasks" />
      ) : sections.length === 0 ? (
        <EmptyState icon={<HashIcon />} title="No open tasks with this tag" description="Completed ones are under Show completed." />
      ) : (
        <TaskList sections={sections} projectOf={projectOf} />
      )}
      {options.showDone ? <CompletedSection tasks={sortCompleted(done.data ?? [])} loading={done.isLoading} projectOf={projectOf} /> : null}
      <TaskSheet />
    </>
  );
}

export const tags = defineFeature({
  id: "tags",
  routes: [
    { path: "/tags", component: TagsPage },
    { path: "/tags/:tag", component: TagPage, title: "Tag" },
  ],
  nav: { label: "Tags", icon: TagIcon, order: 4 },
});
