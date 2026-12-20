import { defineFeature, type RouteProps } from "@overbuilt/runtime";
import { TaskDetail } from "../../components/TaskDetail";

/* A task on its own page, at the address emails link to: /tasks/:id. */

function TaskPage({ params }: RouteProps) {
  const id = params.id!;
  return (
    <div className="tk-task-page">
      <TaskDetail key={id} taskId={id} variant="page" hrefFor={(taskId) => `/tasks/${taskId}`} />
    </div>
  );
}

export const taskPage = defineFeature({
  id: "task",
  routes: [{ path: "/tasks/:id", component: TaskPage, title: "Task" }],
});
