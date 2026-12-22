import { SIGN_IN_URL, SIGN_UP_URL } from "../../links";
import dark from "./tasks-dark.webp";
import light from "./tasks-light.webp";

export const TASKS_ID = "tasks";

const ALT = "Overbuilt Tasks: a project's tasks grouped by due date, with one open beside the list showing its status, notes and subtasks.";

/** What you can use today, under the machine that ticks one box. */
export function Tasks() {
  return (
    <section className="www-tasks" id={TASKS_ID} aria-labelledby="tasks-title">
      <div className="www-column">
        <h2 id="tasks-title">Tasks ticks the rest.</h2>
        <p>
          The machine does one box. <strong>Overbuilt Tasks</strong> is for all the others: projects you share, what needs you today, and an MCP server, so your AI assistant can
          work the list too.
        </p>
        <p className="www-tasks-actions">
          <a className="www-button" href={SIGN_UP_URL}>
            Create an account
          </a>
          <a className="www-text-link" href={SIGN_IN_URL}>
            Sign in
          </a>
        </p>
      </div>
      <div className="www-tasks-shot">
        <img className="www-only-light" src={light} alt={ALT} width={2560} height={1600} loading="lazy" decoding="async" />
        <img className="www-only-dark" src={dark} alt={ALT} width={2560} height={1600} loading="lazy" decoding="async" />
      </div>
    </section>
  );
}
