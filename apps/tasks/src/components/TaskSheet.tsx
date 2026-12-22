import { setSearchParams, useSearchParams } from "@overbuilt/runtime";
import { ResizeHandle, Sheet, cx, useMediaQuery } from "@overbuilt/ui";
import { useRef, useState, type CSSProperties, type ReactNode } from "react";
import { useClickOutside } from "../lib/clickOutside";
import { LIST_MIN, PANE_MIN, loadPaneWidth, savePaneWidth } from "./paneWidth";
import { TaskDetail } from "./TaskDetail";
import { useTaskHref } from "./TaskList";

/** Wide enough to keep the list usable while a task is open over it. */
const SIDE_BY_SIDE = "(min-width: 1100px)";

/**
 * A list page's body: the list scrolls on its own, and the task named by
 * ?task= opens over its right side (or, on narrow screens, in a sheet), so
 * opening a task never loses your place. The pane's left edge drags to resize
 * it, and the width is remembered; a click outside closes it.
 */
export function TaskListBody({ children, top, className }: { children: ReactNode; /** Pinned above the list, such as quick add. */ top?: ReactNode; className?: string }) {
  const query = useSearchParams();
  const taskId = query.get("task");
  const href = useTaskHref();
  const wide = useMediaQuery(SIDE_BY_SIDE);
  const close = () => setSearchParams({ task: null }, { replace: true });
  const beside = wide && Boolean(taskId);
  const split = useRef<HTMLDivElement>(null);
  const pane = useRef<HTMLElement>(null);
  useClickOutside(pane, beside, close);
  const [width, setWidth] = useState(loadPaneWidth);
  const resize = (next: number | null) => {
    setWidth(next);
    savePaneWidth(next);
  };
  const maxWidth = () => (split.current?.offsetWidth ?? 0) - LIST_MIN;
  // The width it's heading to, not the one on screen, which may be mid-animation.
  const currentWidth = () => (width === null ? (pane.current?.offsetWidth ?? PANE_MIN) : Math.max(PANE_MIN, Math.min(width, maxWidth())));
  const style = width === null ? undefined : ({ "--tk-pane-width": `${width}px` } as CSSProperties);
  return (
    <div className="tk-split" data-open={beside || undefined} ref={split} style={style}>
      <div className="tk-list-col">
        {top}
        <div className={cx("tk-list-scroll", className)}>{children}</div>
      </div>
      {beside && taskId ? (
        <aside className="tk-pane" aria-label="Task" id="tk-pane" ref={pane}>
          <ResizeHandle
            label="Resize task panel"
            controls="tk-pane"
            size={currentWidth}
            min={PANE_MIN}
            max={maxWidth}
            onResize={resize}
            onReset={() => resize(null)}
          />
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
