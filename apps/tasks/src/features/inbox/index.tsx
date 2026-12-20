import { defineFeature } from "@overbuilt/runtime";
import { PageHeader } from "@overbuilt/shell";
import { InboxIcon, Skeleton } from "@overbuilt/ui";
import { LoadError } from "../../components/atoms";
import { TaskListSkeleton } from "../../components/TaskList";
import { ProjectTaskView } from "../../components/views";
import { useProjects } from "../../lib/queries";

/* The inbox: everyone's private project, where tasks land unless filed elsewhere. */

function InboxPage() {
  const projects = useProjects();
  const inbox = projects.data?.find((p) => p.isInbox);
  return (
    <>
      <PageHeader title="Inbox" description="Your private list. Tasks land here until you file them in a project." />
      {projects.isLoading ? (
        <>
          <Skeleton width="100%" height="2.75rem" />
          <TaskListSkeleton />
        </>
      ) : projects.isError || !inbox ? (
        <LoadError error={projects.error} retry={() => void projects.refetch()} what="your inbox" />
      ) : (
        <ProjectTaskView project={inbox} emptyHint="Capture anything here, then sort it into projects when you're ready." />
      )}
    </>
  );
}

export const inbox = defineFeature({
  id: "inbox",
  routes: [{ path: "/inbox", component: InboxPage }],
  nav: { label: "Inbox", icon: InboxIcon, order: 1 },
});
