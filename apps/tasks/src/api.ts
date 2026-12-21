import { CommentsClient, HomeClient, ProjectsClient, TasksClient, WorkspacesClient } from "@contracts/tasks/v1/client";
import { createClient } from "@overbuilt/runtime";

// Every tasks client, built once through the runtime so the API origin and
// credentials are applied the same way everywhere.
export const projectsApi = createClient(ProjectsClient);
export const tasksApi = createClient(TasksClient);
export const commentsApi = createClient(CommentsClient);
export const homeApi = createClient(HomeClient);
export const workspacesApi = createClient(WorkspacesClient);
