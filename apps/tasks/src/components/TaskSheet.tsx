import { setSearchParams, useSearchParams } from "@overbuilt/runtime";
import { Sheet } from "@overbuilt/ui";
import { TaskDetail } from "./TaskDetail";
import { useTaskHref } from "./TaskList";

/**
 * The task named by ?task= on any list page, in a side panel over the list.
 * Every list page renders one, so a task opens without losing your place.
 */
export function TaskSheet() {
  const query = useSearchParams();
  const taskId = query.get("task");
  const href = useTaskHref();
  const close = () => setSearchParams({ task: null }, { replace: true });
  return (
    <Sheet open={Boolean(taskId)} onOpenChange={(open) => !open && close()} label="Task">
      {taskId ? <TaskDetail key={taskId} taskId={taskId} variant="sheet" onClose={close} hrefFor={href} /> : null}
    </Sheet>
  );
}
