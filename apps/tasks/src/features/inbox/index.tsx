import { defineFeature } from "@overbuilt/runtime";
import { PageBody, PageHeader } from "@overbuilt/shell";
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
        <PageBody flush>
          <Skeleton width="100%" height="2.75rem" />
          <TaskListSkeleton />
        </PageBody>
      ) : projects.isError || !inbox ? (
        <PageBody>
          <LoadError error={projects.error} retry={() => void projects.refetch()} what="your inbox" />
        </PageBody>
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
