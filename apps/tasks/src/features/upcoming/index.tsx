import { defineFeature } from "@overbuilt/runtime";
import { PageHeader } from "@overbuilt/shell";
import { CalendarIcon, EmptyState, Select } from "@overbuilt/ui";
import { useId, useMemo, useState } from "react";
import { LoadError } from "../../components/atoms";
import { QuickAdd } from "../../components/QuickAdd";
import { TaskList, TaskListSkeleton } from "../../components/TaskList";
import { TaskSheet } from "../../components/TaskSheet";
import { useProjectLookup } from "../../components/views";
import { addDays } from "../../lib/dates";
import { groupByDay } from "../../lib/grouping";
import { useTaskList, useToday } from "../../lib/queries";

/* Every open task with a due date in the next weeks, across projects, day by day. */

const RANGES = [
  { days: 7, label: "Next 7 days" },
  { days: 14, label: "Next 2 weeks" },
  { days: 31, label: "Next month" },
];

function UpcomingPage() {
  const today = useToday();
  const id = useId();
  const [days, setDays] = useState(14);
  const tasks = useTaskList({ dueBefore: addDays(today, days), limit: 500 });
  const projectOf = useProjectLookup();
  const sections = useMemo(() => groupByDay(tasks.data ?? [], today), [tasks.data, today]);

  return (
    <>
      <PageHeader
        title="Upcoming"
        description="Open tasks with a due date, across all your projects."
        actions={
          <label className="tk-toolbar-group" htmlFor={id}>
            <span className="ob-sr-only">Range</span>
            <Select id={id} value={String(days)} onChange={(e) => setDays(Number(e.currentTarget.value))}>
              {RANGES.map((r) => (
                <option key={r.days} value={r.days}>
                  {r.label}
                </option>
              ))}
            </Select>
          </label>
        }
      />
      <QuickAdd placeholder="Add a task due today" defaults={{ dueDate: today }} />
      {tasks.isLoading ? (
        <TaskListSkeleton />
      ) : tasks.isError ? (
        <LoadError error={tasks.error} retry={() => void tasks.refetch()} what="upcoming tasks" />
      ) : sections.length === 0 ? (
        <EmptyState icon={<CalendarIcon />} title="Nothing scheduled" description="Tasks with a due date in this range show up here, day by day." />
      ) : (
        <TaskList sections={sections} projectOf={projectOf} />
      )}
      <TaskSheet />
    </>
  );
}

export const upcoming = defineFeature({
  id: "upcoming",
  routes: [{ path: "/upcoming", component: UpcomingPage }],
  nav: { label: "Upcoming", icon: CalendarIcon, order: 2 },
});
