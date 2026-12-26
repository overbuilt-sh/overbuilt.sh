import { Link, runtimeConfig, useQueryClient } from "@overbuilt/runtime";
import { Button, CheckIcon, CopyIcon, ExternalLinkIcon, LinkIcon, WorkingMark, copyText, toast } from "@overbuilt/ui";
import { AppLogo } from "@overbuilt/ui/app-logo";
import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { homeApi } from "../../api";
import type { FirstSteps as Steps } from "../../lib/model";
import { TASKS_KEY, useFirstSteps, useTasksMutation } from "../../lib/queries";
import { CONNECT_APPS, IMPORT_PROMPT, WORK_PROMPT, type ConnectApp } from "./connect";
import "./first-steps.css";

/*
 * Getting an AI app to work on your tasks, for people who are new. The server
 * says when each step has really happened, so nothing here is ticked by hand.
 * Someone who joined another person's project only needs the first step.
 */

const REFRESH_MS = 5_000;

const finished = (steps: Steps) => (steps.joined ? steps.connected : steps.connected && steps.added && steps.claimed);

export function FirstSteps() {
  const steps = useFirstSteps();
  const queryClient = useQueryClient();
  const waiting = Boolean(steps.data && !steps.data.closed && !finished(steps.data));

  // What an app does shows up as it happens, here and in the lists around this.
  useEffect(() => {
    if (!waiting) return;
    const timer = setInterval(() => {
      if (document.visibilityState === "visible") void queryClient.invalidate(TASKS_KEY);
    }, REFRESH_MS);
    return () => clearInterval(timer);
  }, [waiting, queryClient]);

  if (!steps.data || steps.data.closed) return null;
  return <FirstStepsCard steps={steps.data} />;
}

function FirstStepsCard({ steps }: { steps: Steps }) {
  const close = useTasksMutation(() => homeApi.closeFirstSteps({}), { errorTitle: "Couldn't put this away" });
  const all = finished(steps);
  const app = steps.app ?? "Your app";
  const current = !steps.connected ? 1 : !steps.added ? 2 : 3;

  return (
    <section className="first-steps" aria-labelledby="first-steps-heading">
      <header className="first-steps-header">
        <div>
          <h2 id="first-steps-heading">{all ? "You're all set" : steps.joined ? "Connect your AI app" : "Put your AI app to work"}</h2>
          <p>
            {all
              ? steps.joined
                ? `${app} can now see this work and pick up tasks.`
                : `Ask ${app} for the next task whenever you like. You'll see what it's working on here.`
              : steps.joined
                ? "So it can see the project you joined and pick up tasks from it."
                : "Three steps, and each ticks itself off when it's done."}
          </p>
        </div>
        <Button variant={all ? "default" : "ghost"} size="sm" onClick={() => close.mutate()} loading={close.isPending}>
          {all ? "Done" : "Skip"}
        </Button>
      </header>

      {steps.joined ? (
        steps.connected ? null : (
          <div className="first-steps-only">
            <Connect />
          </div>
        )
      ) : (
        <ol className="first-steps-list" aria-live="polite">
          <Step number={1} current={current} done={steps.connected} title="Connect your AI app" doneTitle={`${app} is connected`}>
            <Connect />
          </Step>
          <Step number={2} current={current} done={steps.added} title="Bring your tasks in" doneTitle={`${app} added your first tasks`}>
            <Prompt text={IMPORT_PROMPT} label="prompt to bring your tasks in" hint={`Paste this into ${app}. It shows you the list before adding anything.`} waiting="Waiting for the first task" />
          </Step>
          <Step
            number={3}
            current={current}
            done={steps.claimed}
            title="Watch it work"
            doneTitle={`${app} started on a task`}
            aside={
              steps.claimedTaskId ? (
                <Link to={`/tasks/${steps.claimedTaskId}`} className="ob-button" data-variant="outline" data-size="sm">
                  See the task
                </Link>
              ) : null
            }
          >
            <Prompt text={WORK_PROMPT} label="prompt to start on a task" hint={`Paste this into ${app}. The task shows who's working on it while it lasts.`} waiting="Waiting for it to start on a task" />
          </Step>
        </ol>
      )}
    </section>
  );
}

function Step({
  number,
  current,
  done,
  title,
  doneTitle,
  aside,
  children,
}: {
  number: number;
  current: number;
  done: boolean;
  title: string;
  doneTitle: string;
  aside?: ReactNode;
  children: ReactNode;
}) {
  const open = !done && number === current;
  return (
    <li className="first-step" data-state={done ? "done" : open ? "current" : "next"} aria-current={open ? "step" : undefined}>
      <span className="first-step-mark" aria-hidden="true">
        {done ? <CheckIcon /> : number}
      </span>
      <div className="first-step-body">
        <div className="first-step-title">
          <h3>{done ? doneTitle : title}</h3>
          {done ? aside : null}
        </div>
        {open ? children : null}
      </div>
    </li>
  );
}

/** The address apps connect to. */
const mcpUrl = () => `${runtimeConfig().apiUrl || window.location.origin}/tasks/v1/mcp`;

function Connect() {
  const [app, setApp] = useState<ConnectApp>(CONNECT_APPS[0]!);
  const url = mcpUrl();
  const code = app.command?.(url) ?? (app.address ? url : null);
  const link = app.link?.href(url);
  return (
    <div className="first-step-content">
      <AppPicker value={app} onChange={setApp} />
      {code ? <CopyBlock key={app.id} text={code} code label={app.command ? "command" : "address"} /> : null}
      {link ? (
        <a
          className="ob-button first-step-link"
          data-variant={code ? "outline" : "default"}
          data-size="sm"
          href={link}
          {...(link.startsWith("https:") ? { target: "_blank", rel: "noreferrer" } : {})}
        >
          {app.link!.label}
          <ExternalLinkIcon />
        </a>
      ) : null}
      <p className="first-step-hint">{app.hint}</p>
      <Waiting>Waiting for it to connect</Waiting>
    </div>
  );
}

function AppPicker({ value, onChange }: { value: ConnectApp; onChange: (app: ConnectApp) => void }) {
  const refs = useRef<Array<HTMLButtonElement | null>>([]);
  const onKeyDown = (e: KeyboardEvent, index: number) => {
    const by = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
    if (!by) return;
    e.preventDefault();
    const to = (index + by + CONNECT_APPS.length) % CONNECT_APPS.length;
    onChange(CONNECT_APPS[to]!);
    refs.current[to]?.focus();
  };
  return (
    <div className="first-step-apps" role="radiogroup" aria-label="Your AI app">
      {CONNECT_APPS.map((app, i) => (
        <button
          key={app.id}
          ref={(el) => {
            refs.current[i] = el;
          }}
          type="button"
          role="radio"
          aria-checked={app === value}
          tabIndex={app === value ? 0 : -1}
          className="first-step-app"
          onClick={() => onChange(app)}
          onKeyDown={(e) => onKeyDown(e, i)}
        >
          {app.id === "other" ? <LinkIcon /> : <AppLogo name={app.logo ?? app.name} />}
          {app.name}
        </button>
      ))}
    </div>
  );
}

function Prompt({ text, label, hint, waiting }: { text: string; label: string; hint: string; waiting: string }) {
  return (
    <div className="first-step-content">
      <CopyBlock text={text} label={label} />
      <p className="first-step-hint">{hint}</p>
      <Waiting>{waiting}</Waiting>
    </div>
  );
}

function Waiting({ children }: { children: ReactNode }) {
  return (
    <p className="first-step-waiting">
      <WorkingMark />
      {children}
    </p>
  );
}

function CopyBlock({ text, label, code = false }: { text: string; label: string; code?: boolean }) {
  const [copied, setCopied] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const copy = async () => {
    if (!(await copyText(text))) {
      toast.error("Couldn't copy it", "Select the text and copy it yourself.");
      return;
    }
    setCopied(true);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setCopied(false), 2000);
  };
  return (
    <div className="first-step-copy" data-code={code || undefined}>
      {code ? <code>{text}</code> : <p>{text}</p>}
      <Button size="sm" variant={copied ? "outline" : "default"} onClick={() => void copy()} aria-label={`Copy the ${label}`}>
        {copied ? <CheckIcon /> : <CopyIcon />}
        {copied ? "Copied" : "Copy"}
      </Button>
    </div>
  );
}
