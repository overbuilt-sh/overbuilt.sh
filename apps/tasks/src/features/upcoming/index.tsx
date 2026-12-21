import { defineFeature } from "@overbuilt/runtime";
import { PageHeader } from "@overbuilt/shell";
import { CalendarIcon, EmptyState } from "@overbuilt/ui";
import { useMemo, useState } from "react";
import { LoadError } from "../../components/atoms";
import { QuickAdd } from "../../components/QuickAdd";
import { TaskList, TaskListSkeleton } from "../../components/TaskList";
import { TaskListBody } from "../../components/TaskSheet";
import { ListToolbar, ViewTabs, useProjectLookup } from "../../components/views";
import { addDays } from "../../lib/dates";
import { groupByDay } from "../../lib/grouping";
import { useTaskList, useToday } from "../../lib/queries";

/* Every open task with a due date in the next weeks, across projects, day by day. */

const RANGES = [
  { value: "7", label: "7 days" },
  { value: "14", label: "2 weeks" },
  { value: "31", label: "Month" },
];

function UpcomingPage() {
  const today = useToday();
  const [days, setDays] = useState("14");
  const tasks = useTaskList({ dueBefore: addDays(today, Number(days)), limit: 500 });
  const projectOf = useProjectLookup();
  const sections = useMemo(() => groupByDay(tasks.data ?? [], today), [tasks.data, today]);

  return (
    <>
      <PageHeader title="Upcoming" description="Open tasks with a due date, across all your projects." />
      <ListToolbar tabs={<ViewTabs label="Range" value={days} onChange={setDays} tabs={RANGES} />} count={tasks.data?.length} />
      <TaskListBody top={<QuickAdd placeholder="Add a task due today" defaults={{ dueDate: today }} variant="row" />}>
      {tasks.isLoading ? (
        <TaskListSkeleton />
      ) : tasks.isError ? (
        <LoadError error={tasks.error} retry={() => void tasks.refetch()} what="upcoming tasks" />
      ) : sections.length === 0 ? (
        <EmptyState icon={<CalendarIcon />} title="Nothing scheduled" description="Tasks with a due date in this range show up here, day by day." />
      ) : (
        <TaskList sections={sections} projectOf={projectOf} />
      )}
      </TaskListBody>
    </>
  );
}

export const upcoming = defineFeature({
  id: "upcoming",
  routes: [{ path: "/upcoming", component: UpcomingPage }],
  nav: { label: "Upcoming", icon: CalendarIcon, order: 2 },
});
