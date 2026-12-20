import type { Feature } from "@overbuilt/runtime";
import { apiExplorer } from "./api-explorer";
import { home } from "./home";
import { inbox } from "./inbox";
import { notifications } from "./notifications";
import { projects } from "./projects";
import { search } from "./search";
import { tags } from "./tags";
import { taskPage } from "./task";
import { upcoming } from "./upcoming";

/** tasks.overbuilt.sh is this list. */
export const features: Feature[] = [home, inbox, upcoming, search, tags, notifications, projects, taskPage, ...apiExplorer];
