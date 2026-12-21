import { Link, defineFeature, setSearchParams, useSearchParams } from "@overbuilt/runtime";
import { PageHeader } from "@overbuilt/shell";
import { Button, EmptyState, HashIcon, SearchIcon, XIcon } from "@overbuilt/ui";
import { useEffect, useMemo, useState } from "react";
import { LoadError } from "../../components/atoms";
import { TaskList, TaskListSkeleton } from "../../components/TaskList";
import { TaskListBody } from "../../components/TaskSheet";
import { ListToolbar, useProjectLookup } from "../../components/views";
import { sortPressing } from "../../lib/grouping";
import { isOpen, normalizeTag } from "../../lib/model";
import { useTags, useTaskList } from "../../lib/queries";
import "./search.css";

/* Search titles and notes across every project, with the query in the URL. */

function SearchPage() {
  const params = useSearchParams();
  const q = params.get("q") ?? "";
  const all = params.get("all") === "1";
  const mine = params.get("mine") === "1";
  const [draft, setDraft] = useState(q);
  const projectOf = useProjectLookup();
  const tags = useTags();
  // Search reads titles and notes; a tag named like the query is one click away.
  const tagMatches = useMemo(() => {
    const needle = normalizeTag(q);
    if (!needle) return [];
    return (tags.data ?? []).filter((t) => t.name.includes(needle)).slice(0, 5);
  }, [tags.data, q]);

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
      <ListToolbar
        tabs={
          <div className="tk-viewtabs" role="group" aria-label="Filters">
            <button type="button" className="tk-viewtab" aria-pressed={mine} onClick={() => setSearchParams({ mine: mine ? null : "1" })}>
              Assigned to me
            </button>
            <button type="button" className="tk-viewtab" aria-pressed={all} onClick={() => setSearchParams({ all: all ? null : "1" })}>
              Include completed
            </button>
          </div>
        }
        count={enabled && results.data ? tasks.length : undefined}
        noun={tasks.length === 200 ? "(first 200)" : tasks.length === 1 ? "match" : "matches"}
      />
      <TaskListBody
        top={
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
          {draft ? (
            <Button
              type="button"
              variant="ghost"
              size="icon-sm"
              aria-label="Clear the search"
              onClick={() => {
                setDraft("");
                setSearchParams({ q: null });
              }}
            >
              <XIcon />
            </Button>
          ) : null}
        </div>
      </form>
        }
      >
      {tagMatches.length > 0 ? (
        <div className="search-tags" aria-label="Matching tags">
          <span className="tk-quiet">Tags</span>
          {tagMatches.map((t) => (
            <Link key={t.name} to={`/tags/${encodeURIComponent(t.name)}`} className="search-tag">
              <HashIcon />
              {t.name}
              <span>{t.openCount} open</span>
            </Link>
          ))}
        </div>
      ) : null}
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
        <TaskList sections={[{ id: "results", label: "", tasks }]} projectOf={projectOf} />
      )}
      </TaskListBody>
    </>
  );
}

export const search = defineFeature({
  id: "search",
  routes: [{ path: "/search", component: SearchPage }],
  nav: { label: "Search", icon: SearchIcon, order: 3 },
});
