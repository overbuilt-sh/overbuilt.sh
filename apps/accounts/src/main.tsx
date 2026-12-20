import { createApp } from "@overbuilt/runtime";
import "@overbuilt/ui/styles.css";
import { features } from "./features";
import { NotFound } from "./shell/NotFound";
import { Shell } from "./shell/Shell";

createApp({ name: "Overbuilt Accounts", features, shell: Shell, notFound: NotFound }).mount();
