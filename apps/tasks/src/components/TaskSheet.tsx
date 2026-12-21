import { setSearchParams, useSearchParams } from "@overbuilt/runtime";
import { Sheet, cx, useMediaQuery } from "@overbuilt/ui";
import type { ReactNode } from "react";
import { TaskDetail } from "./TaskDetail";
import { useTaskHref } from "./TaskList";

/** Wide enough to show a task beside its list rather than over it. */
const SIDE_BY_SIDE = "(min-width: 1100px)";

/**
 * A list page's body: the list scrolls on its own, and the task named by
 * ?task= opens beside it (or, on narrow screens, in a panel over it), so
 * opening a task never loses your place.
 */
export function TaskListBody({ children, top, className }: { children: ReactNode; /** Pinned above the list, such as quick add. */ top?: ReactNode; className?: string }) {
  const query = useSearchParams();
  const taskId = query.get("task");
  const href = useTaskHref();
  const wide = useMediaQuery(SIDE_BY_SIDE);
  const close = () => setSearchParams({ task: null }, { replace: true });
  const beside = wide && Boolean(taskId);
  return (
    <div className="tk-split" data-open={beside || undefined}>
      <div className="tk-list-col">
        {top}
        <div className={cx("tk-list-scroll", className)}>{children}</div>
      </div>
      {beside && taskId ? (
        <aside className="tk-pane" aria-label="Task">
          <TaskDetail key={taskId} taskId={taskId} variant="pane" onClose={close} hrefFor={href} />
        </aside>
      ) : null}
      {wide ? null : (
        <Sheet open={Boolean(taskId)} onOpenChange={(open) => !open && close()} label="Task" className="tk-sheet">
          {taskId ? <TaskDetail key={taskId} taskId={taskId} variant="sheet" onClose={close} hrefFor={href} /> : null}
        </Sheet>
      )}
    </div>
  );
}
