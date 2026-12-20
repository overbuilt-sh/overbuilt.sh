// The design system's styles load first, so the shell's and features' styles can build on them.
import "@overbuilt/ui/styles.css";
import { createApp } from "@overbuilt/runtime";
import { NotFound, createShell } from "@overbuilt/shell";
import "./components/tasks.css";
import { features } from "./features";

const Shell = createShell({ app: "tasks", name: "Tasks", contentWidth: "56rem" });

createApp({ name: "Overbuilt Tasks", features, shell: Shell, notFound: NotFound }).mount();
