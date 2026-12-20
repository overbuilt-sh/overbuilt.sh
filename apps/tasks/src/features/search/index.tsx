import { defineFeature, setSearchParams, useSearchParams } from "@overbuilt/runtime";
import { PageHeader } from "@overbuilt/shell";
import { EmptyState, SearchIcon, Switch } from "@overbuilt/ui";
import { useEffect, useMemo, useState } from "react";
import { LoadError } from "../../components/atoms";
import { TaskList, TaskListSkeleton } from "../../components/TaskList";
import { TaskSheet } from "../../components/TaskSheet";
import { useProjectLookup } from "../../components/views";
import { sortPressing } from "../../lib/grouping";
import { isOpen } from "../../lib/model";
import { useTaskList } from "../../lib/queries";
import "./search.css";

/* Search titles and notes across every project, with the query in the URL. */

function SearchPage() {
  const params = useSearchParams();
  const q = params.get("q") ?? "";
  const all = params.get("all") === "1";
  const mine = params.get("mine") === "1";
  const [draft, setDraft] = useState(q);
  const projectOf = useProjectLookup();

  // Typing updates the URL after a pause, so results don't refetch on every key.
  useEffect(() => {
    const trimmed = draft.trim();
    if (trimmed === q) return;
    const timer = window.setTimeout(() => setSearchParams({ q: trimmed || null }), 250);
    return () => window.clearTimeout(timer);
  }, [draft, q]);
  useEffect(() => setDraft((d) => (d.trim() === q ? d : q)), [q]);

  const enabled = q.length > 0 || mine;
  const results = useTaskList(
    { ...(q ? { q } : {}), ...(all ? { status: "all" } : {}), ...(mine ? { assignee: "me" } : {}), limit: 200 },
    { enabled },
  );
  const tasks = useMemo(() => {
    const list = results.data ?? [];
    return [...list.filter(isOpen).sort(sortPressing), ...list.filter((t) => !isOpen(t))];
  }, [results.data]);

  return (
    <>
      <PageHeader title="Search" description="Find tasks by words in their title or notes, across all your projects." />
      <form
        role="search"
        className="search-form"
        onSubmit={(e) => {
          e.preventDefault();
          setSearchParams({ q: draft.trim() || null });
        }}
      >
        <div className="search-field">
          <SearchIcon />
          <input
            type="search"
            value={draft}
            onChange={(e) => setDraft(e.currentTarget.value)}
            placeholder="Search tasks"
            aria-label="Search tasks"
            maxLength={200}
            autoFocus
          />
        </div>
        <div className="search-filters">
          <Switch label="Assigned to me" checked={mine} onCheckedChange={(on) => setSearchParams({ mine: on ? "1" : null })} />
          <Switch label="Include completed" checked={all} onCheckedChange={(on) => setSearchParams({ all: on ? "1" : null })} />
        </div>
      </form>
      {!enabled ? (
        <EmptyState icon={<SearchIcon />} title="Search your tasks" description="Type a word or two. Results come from every project you're in." bordered={false} />
      ) : results.isLoading ? (
        <TaskListSkeleton rows={3} />
      ) : results.isError ? (
        <LoadError error={results.error} retry={() => void results.refetch()} what="results" />
      ) : tasks.length === 0 ? (
        <EmptyState
          icon={<SearchIcon />}
          title="No matching tasks"
          description={all ? "Try other words." : "Try other words, or include completed tasks."}
        />
      ) : (
        <>
          <p className="tk-quiet" aria-live="polite">
            {tasks.length === 200 ? "Showing the first 200 matches" : `${tasks.length} match${tasks.length === 1 ? "" : "es"}`}
          </p>
          <TaskList sections={[{ id: "results", label: "", tasks }]} projectOf={projectOf} />
        </>
      )}
      <TaskSheet />
    </>
  );
}

export const search = defineFeature({
  id: "search",
  routes: [{ path: "/search", component: SearchPage }],
  nav: { label: "Search", icon: SearchIcon, order: 3 },
});
