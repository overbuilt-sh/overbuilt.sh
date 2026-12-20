import {
  Alert,
  Badge,
  Button,
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
  ConfirmDialog,
  Dialog,
  EmptyState,
  DatabaseIcon,
  DropdownMenu,
  DropdownMenuItem,
  MoreHorizontalIcon,
  PencilIcon,
  PlusIcon,
  RefreshIcon,
  Skeleton,
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
  TrashIcon,
  copyText,
  toast,
  CopyIcon,
  type BadgeVariant,
} from "@overbuilt/ui";
import { useId, useState, type ComponentType, type FormEvent, type ReactNode } from "react";
import { apiRequest, errorMessage } from "../api";
import { formatDateTime, formatRelative } from "../format";
import { useMutation, useQuery, useQueryClient } from "../query";
import { fillPath, operationFields, queryKeyFor, type GroupModel, type ResourceModel, type StandaloneModel } from "./derive";
import { humanize, initialValues, singular, toPayload, validateValues, type Column, type FieldSpec, type FormValues } from "./fields";
import { SchemaFields } from "./form";
import type { Operation } from "./openapi";
import "./schema.css";

/** What a hand-written override for one operation receives. */
export interface OperationViewProps {
  op: Operation;
  /** Runs the operation with the given path/query params and body. */
  run: (input: { params?: Record<string, unknown>; query?: Record<string, unknown>; body?: unknown }) => Promise<unknown>;
}

export type OperationOverrides = Record<string, false | ComponentType<OperationViewProps>>;

function runOperation(op: Operation, input: { params?: Record<string, unknown>; query?: Record<string, unknown>; body?: unknown }) {
  return apiRequest({
    method: op.method.toUpperCase(),
    path: fillPath(op.path, input.params ?? {}),
    ...(input.query ? { query: input.query as Record<string, string> } : {}),
    ...(input.body !== undefined ? { body: input.body } : {}),
  });
}

const METHOD_VARIANT: Record<string, BadgeVariant> = { get: "info", post: "success", put: "warning", patch: "warning", delete: "destructive" };

export function MethodBadge({ op }: { op: Operation }) {
  return (
    <span className="ob-schema-endpoint">
      <Badge variant={METHOD_VARIANT[op.method] ?? "secondary"} className="ob-schema-method">
        {op.method.toUpperCase()}
      </Badge>
      <code>{op.path}</code>
    </span>
  );
}

/** Invalidate the derived cache for the service and the hand-written one (["identity", ...]). */
function useInvalidateService() {
  const client = useQueryClient();
  return (op: Operation) => Promise.all([client.invalidate(["api", op.service]), client.invalidate([op.service])]);
}

/* ---------- Group page: one per TypeSpec interface ---------- */

export function GroupPage({ group, overrides }: { group: GroupModel; overrides: OperationOverrides }) {
  return (
    <div className="ob-schema-page">
      <header className="ob-schema-page-header">
        <div>
          <p className="ob-schema-eyebrow">
            <code>/{group.service}</code> · generated from the contract
          </p>
          <h1>{group.label}</h1>
          {group.description ? <p className="ob-muted">{group.description}</p> : null}
        </div>
      </header>
      {group.resources.map((resource) => (
        <ResourceView key={resource.path} resource={resource} />
      ))}
      {group.operations.length > 0 ? (
        <section className="ob-schema-section" aria-label="Operations">
          {group.resources.length > 0 ? <h2 className="ob-schema-section-title">Other operations</h2> : null}
          {group.operations.map((model) => {
            const Override = overrides[model.op.id];
            if (Override) return <Override key={model.op.id} op={model.op} run={(input) => runOperation(model.op, input)} />;
            return <StandaloneView key={model.op.id} model={model} />;
          })}
        </section>
      ) : null}
    </div>
  );
}

/* ---------- Resources: list + create + row actions ---------- */

type Row = Record<string, unknown>;

export function ResourceView({ resource }: { resource: ResourceModel }) {
  const key = queryKeyFor(resource.path);
  const list = useQuery(key, () => runOperation(resource.list, {}) as Promise<Record<string, unknown>>);
  const rows = (list.data?.[resource.itemsKey] as Row[] | undefined) ?? [];
  const [creating, setCreating] = useState(false);
  const [editing, setEditing] = useState<Row | null>(null);
  const [deleting, setDeleting] = useState<Row | null>(null);
  const invalidate = useInvalidateService();
  const itemLabel = singular(resource.label);
  const rowId = (row: Row, param: string) => String(row[param] ?? row.id ?? "");
  const hasActions = Boolean(resource.update || resource.remove);

  return (
    <Card>
      <CardHeader
        actions={
          <>
            <Button variant="ghost" size="icon-sm" aria-label={`Refresh ${resource.label.toLowerCase()}`} onClick={() => void list.refetch()} disabled={list.isFetching}>
              <RefreshIcon className={list.isFetching ? "ob-spin-slow" : undefined} />
            </Button>
            {resource.create ? (
              <Button size="sm" onClick={() => setCreating(true)}>
                <PlusIcon />
                New {itemLabel.toLowerCase()}
              </Button>
            ) : null}
          </>
        }
      >
        <CardTitle as="h2">{resource.label}</CardTitle>
        <CardDescription>
          <MethodBadge op={resource.list} />
        </CardDescription>
      </CardHeader>
      <CardContent className="ob-schema-table-content">
        {list.isLoading ? (
          <TableSkeleton columns={Math.max(resource.columns.length, 2)} />
        ) : list.isError ? (
          <Alert
            variant="destructive"
            title={`Couldn't load ${resource.label.toLowerCase()}`}
            action={
              <Button size="sm" variant="outline" onClick={() => void list.refetch()}>
                Retry
              </Button>
            }
          >
            {errorMessage(list.error)}
          </Alert>
        ) : rows.length === 0 ? (
          <EmptyState
            icon={<DatabaseIcon />}
            title={`No ${resource.label.toLowerCase()} yet`}
            description={resource.create ? `Create one to see it here.` : `Nothing has been recorded.`}
            action={
              resource.create ? (
                <Button size="sm" variant="outline" onClick={() => setCreating(true)}>
                  <PlusIcon />
                  New {itemLabel.toLowerCase()}
                </Button>
              ) : undefined
            }
          />
        ) : (
          <Table label={resource.label}>
            <TableHead>
              <TableRow>
                {resource.columns.map((c) => (
                  <TableHeader key={c.key}>{c.label}</TableHeader>
                ))}
                {hasActions ? (
                  <TableHeader align="right">
                    <span className="ob-sr-only">Actions</span>
                  </TableHeader>
                ) : null}
              </TableRow>
            </TableHead>
            <TableBody>
              {rows.map((row, i) => (
                <TableRow key={String(row.id ?? i)}>
                  {resource.columns.map((c) => (
                    <TableCell key={c.key}>
                      <CellValue column={c} value={row[c.key]} />
                    </TableCell>
                  ))}
                  {hasActions ? (
                    <TableCell align="right">
                      <DropdownMenu
                        align="end"
                        trigger={
                          <Button variant="ghost" size="icon-sm" aria-label={`Actions for ${String(row.name ?? row.id ?? `row ${i + 1}`)}`}>
                            <MoreHorizontalIcon />
                          </Button>
                        }
                      >
                        {resource.update ? (
                          <DropdownMenuItem icon={<PencilIcon />} onSelect={() => setEditing(row)}>
                            Edit
                          </DropdownMenuItem>
                        ) : null}
                        {row.id !== undefined ? (
                          <DropdownMenuItem
                            icon={<CopyIcon />}
                            onSelect={() => void copyText(String(row.id)).then((ok) => ok && toast("ID copied"))}
                          >
                            Copy ID
                          </DropdownMenuItem>
                        ) : null}
                        {resource.remove ? (
                          <DropdownMenuItem icon={<TrashIcon />} variant="destructive" onSelect={() => setDeleting(row)}>
                            Delete
                          </DropdownMenuItem>
                        ) : null}
                      </DropdownMenu>
                    </TableCell>
                  ) : null}
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
      </CardContent>

      {resource.create ? (
        <OperationDialog
          op={resource.create}
          open={creating}
          onOpenChange={setCreating}
          title={`New ${itemLabel.toLowerCase()}`}
          submitLabel="Create"
        />
      ) : null}
      {resource.update && editing ? (
        <OperationDialog
          op={resource.update.op}
          open
          onOpenChange={(open) => !open && setEditing(null)}
          title={`Edit ${itemLabel.toLowerCase()}`}
          submitLabel="Save"
          params={{ [resource.update.param]: rowId(editing, resource.update.param) }}
          initial={editing}
        />
      ) : null}
      {resource.remove ? (
        <ConfirmDialog
          open={deleting !== null}
          onOpenChange={(open) => !open && setDeleting(null)}
          title={`Delete this ${itemLabel.toLowerCase()}?`}
          description={
            deleting ? (
              <>
                <strong>{String(deleting.name ?? deleting.id ?? "")}</strong> will be removed. This can't be undone.
              </>
            ) : undefined
          }
          confirmLabel="Delete"
          onConfirm={async () => {
            if (!deleting || !resource.remove) return;
            try {
              await runOperation(resource.remove.op, { params: { [resource.remove.param]: rowId(deleting, resource.remove.param) } });
              await invalidate(resource.remove.op);
              toast.success(`${itemLabel} deleted`);
            } catch (error) {
              toast.error(`Couldn't delete the ${itemLabel.toLowerCase()}`, errorMessage(error));
              throw error;
            }
          }}
        />
      ) : null}
    </Card>
  );
}

function TableSkeleton({ columns }: { columns: number }) {
  return (
    <div className="ob-schema-skeleton" aria-busy="true" aria-label="Loading">
      {Array.from({ length: 4 }, (_, r) => (
        <div key={r} style={{ display: "grid", gridTemplateColumns: `repeat(${columns}, 1fr)`, gap: "1rem" }}>
          {Array.from({ length: columns }, (_, c) => (
            <Skeleton key={c} height="0.875rem" width={c === 0 ? "70%" : "50%"} />
          ))}
        </div>
      ))}
    </div>
  );
}

export function CellValue({ column, value }: { column: Column; value: unknown }) {
  if (value === null || value === undefined || value === "") {
    // An empty expiry means it never expires, not that it's unknown.
    return <span className="ob-muted">{column.kind === "date" && /^expires/.test(column.key) ? "Never" : "—"}</span>;
  }
  switch (column.kind) {
    case "date":
      return (
        <time dateTime={String(value)} title={formatDateTime(String(value))} className="ob-schema-nowrap">
          {formatRelative(String(value))}
        </time>
      );
    case "boolean":
      return value ? <Badge variant="success">Yes</Badge> : <Badge variant="outline">No</Badge>;
    case "enum":
      return <Badge variant="outline">{String(value)}</Badge>;
    case "code": {
      const text = String(value);
      // Long ids (UUIDs) are shortened; the full value is in the title and "Copy ID".
      return (
        <code className="ob-schema-code" title={text.length > 14 ? text : undefined}>
          {text.length > 14 ? `${text.slice(0, 8)}…${text.slice(-4)}` : text}
        </code>
      );
    }
    case "list": {
      const list = Array.isArray(value) ? value.map(String) : [];
      if (list.length === 0) return <span className="ob-muted">—</span>;
      return (
        <span className="ob-schema-chips">
          {list.slice(0, 3).map((v) => (
            <code key={v} className="ob-schema-code">
              {v}
            </code>
          ))}
          {list.length > 3 ? <span className="ob-muted">+{list.length - 3}</span> : null}
        </span>
      );
    }
    case "count": {
      const n = Array.isArray(value) ? value.length : 0;
      return <span className="ob-muted">{`${n} ${n === 1 ? singular(column.label).toLowerCase() : column.label.toLowerCase()}`}</span>;
    }
    default:
      return (
        <span className="ob-schema-text" title={String(value).length > 40 ? String(value) : undefined}>
          {String(value)}
        </span>
      );
  }
}

/* ---------- Forms for operations ---------- */

interface OperationFormState {
  params: FieldSpec[];
  query: FieldSpec[];
  body: FieldSpec[];
}

function useOperationForm(op: Operation, initial?: Row | null, fixedParams?: Record<string, string>) {
  const fields: OperationFormState = operationFields(op);
  const visibleParams = fields.params.filter((f) => !fixedParams || !(f.name in fixedParams));
  const all = [...visibleParams, ...fields.query, ...fields.body];
  const [values, setValues] = useState<FormValues>(() => initialValues(all, initial ?? undefined));
  const [errors, setErrors] = useState<Record<string, string>>({});

  const build = () => {
    const found = validateValues(all, values);
    setErrors(found);
    if (Object.keys(found).length > 0) return null;
    const params = { ...toPayload(visibleParams, values), ...fixedParams };
    const query = toPayload(fields.query, values);
    const body = op.body ? toPayload(fields.body, values, { nulls: op.method === "patch" && Boolean(initial) }) : undefined;
    return { params, query, body };
  };

  return { all, values, setValues, errors, setErrors, build, reset: () => setValues(initialValues(all, initial ?? undefined)) };
}

function focusFirstError(form: HTMLFormElement | null) {
  requestAnimationFrame(() => form?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus());
}

export function OperationDialog({
  op,
  open,
  onOpenChange,
  title,
  submitLabel,
  params,
  initial,
}: {
  op: Operation;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  submitLabel: string;
  params?: Record<string, string>;
  initial?: Row;
}) {
  const formId = useId();
  const form = useOperationForm(op, initial, params);
  const invalidate = useInvalidateService();
  const [result, setResult] = useState<unknown>(undefined);
  const mutation = useMutation((input: { params: Record<string, unknown>; query: Record<string, unknown>; body: unknown }) => runOperation(op, input), {
    onSuccess: async (data) => {
      await invalidate(op);
      setResult(data);
    },
  });

  const close = (next: boolean) => {
    if (next) return;
    onOpenChange(false);
    setResult(undefined);
    mutation.reset();
    form.reset();
    form.setErrors({});
  };

  const onSubmit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const input = form.build();
    if (!input) return focusFirstError(e.currentTarget);
    mutation.mutate(input);
  };

  return (
    <Dialog
      open={open}
      onOpenChange={close}
      title={result !== undefined ? "Done" : title}
      description={result !== undefined ? "The server answered:" : <MethodBadge op={op} />}
      size="lg"
      dismissible={!mutation.isPending}
      footer={
        result !== undefined ? (
          <Button onClick={() => close(false)}>Close</Button>
        ) : (
          <>
            <Button variant="outline" onClick={() => close(false)} disabled={mutation.isPending}>
              Cancel
            </Button>
            <Button type="submit" form={formId} loading={mutation.isPending}>
              {submitLabel}
            </Button>
          </>
        )
      }
    >
      {result !== undefined ? (
        <ResultView value={result} />
      ) : (
        <form id={formId} onSubmit={onSubmit} noValidate className="ob-schema-form">
          {mutation.error ? (
            <Alert variant="destructive" title="That didn't work">
              {errorMessage(mutation.error)}
            </Alert>
          ) : null}
          <SchemaFields fields={form.all} values={form.values} onChange={form.setValues} errors={form.errors} disabled={mutation.isPending} />
        </form>
      )}
    </Dialog>
  );
}

/* ---------- Standalone operations ---------- */

export function StandaloneView({ model }: { model: StandaloneModel }) {
  if (model.kind === "read") return <ReadView op={model.op} />;
  return <FormView model={model} />;
}

function OperationCard({ op, children, footer }: { op: Operation; children?: ReactNode; footer?: ReactNode }) {
  return (
    <Card>
      <CardHeader>
        <CardTitle as="h3">{humanize(op.summary ?? op.id)}</CardTitle>
        <CardDescription>
          <MethodBadge op={op} />
        </CardDescription>
        {op.description ? <CardDescription>{op.description}</CardDescription> : null}
      </CardHeader>
      {children ? <CardContent>{children}</CardContent> : <div style={{ height: "var(--space-6)" }} />}
      {footer ? <CardFooter>{footer}</CardFooter> : null}
    </Card>
  );
}

function ReadView({ op }: { op: Operation }) {
  const query = useQuery(queryKeyFor(op.path), () => runOperation(op, {}));
  return (
    <OperationCard
      op={op}
      footer={
        <Button variant="outline" size="sm" onClick={() => void query.refetch()} loading={query.isFetching && !query.isLoading}>
          <RefreshIcon />
          Refresh
        </Button>
      }
    >
      {query.isLoading ? (
        <div style={{ display: "grid", gap: "0.75rem" }}>
          <Skeleton width="60%" />
          <Skeleton width="40%" />
          <Skeleton width="50%" />
        </div>
      ) : query.isError ? (
        <Alert variant="destructive" title="Couldn't load this">
          {errorMessage(query.error)}
        </Alert>
      ) : (
        <ResultView value={query.data} />
      )}
    </OperationCard>
  );
}

function FormView({ model }: { model: StandaloneModel }) {
  const { op } = model;
  const prefill = useQuery(model.prefill ? queryKeyFor(model.prefill.path) : ["api", "none"], () => runOperation(model.prefill!, {}) as Promise<Row>, {
    enabled: Boolean(model.prefill),
  });
  if (model.prefill && prefill.isLoading) {
    return (
      <OperationCard op={op}>
        <Skeleton height="2.25rem" />
      </OperationCard>
    );
  }
  return <FormViewInner model={model} initial={prefill.data ?? null} key={prefill.updatedAt} />;
}

function FormViewInner({ model, initial }: { model: StandaloneModel; initial: Row | null }) {
  const { op } = model;
  const form = useOperationForm(op, initial);
  const invalidate = useInvalidateService();
  const [result, setResult] = useState<unknown>(undefined);
  const [confirming, setConfirming] = useState(false);
  const mutation = useMutation((input: { params: Record<string, unknown>; query: Record<string, unknown>; body: unknown }) => runOperation(op, input), {
    onSuccess: async (data) => {
      setResult(data);
      if (op.method !== "get") await invalidate(op);
    },
  });
  const formId = useId();
  const destructive = op.method === "delete";

  const submit = () => {
    const input = form.build();
    if (!input) return false;
    mutation.mutate(input);
    return true;
  };

  return (
    <OperationCard
      op={op}
      footer={
        <>
          {destructive ? (
            <Button variant="destructive" onClick={() => setConfirming(true)} loading={mutation.isPending}>
              Run
            </Button>
          ) : (
            <Button type="submit" form={formId} loading={mutation.isPending} variant={op.method === "get" ? "outline" : "default"}>
              {op.method === "get" ? "Run query" : "Send"}
            </Button>
          )}
        </>
      }
    >
      <form
        id={formId}
        noValidate
        className="ob-schema-form"
        onSubmit={(e) => {
          e.preventDefault();
          if (!submit()) focusFirstError(e.currentTarget);
        }}
      >
        {form.all.length > 0 ? (
          <SchemaFields fields={form.all} values={form.values} onChange={form.setValues} errors={form.errors} disabled={mutation.isPending} />
        ) : (
          <p className="ob-muted">This operation takes no input.</p>
        )}
        {mutation.error ? (
          <Alert variant="destructive" title="That didn't work">
            {errorMessage(mutation.error)}
          </Alert>
        ) : null}
        {result !== undefined && !mutation.error ? (
          <div className="ob-schema-result">
            <p className="ob-schema-result-label">Response</p>
            <ResultView value={result} />
          </div>
        ) : null}
      </form>
      {destructive ? (
        <ConfirmDialog
          open={confirming}
          onOpenChange={setConfirming}
          title={`Run ${humanize(op.summary ?? op.id).toLowerCase()}?`}
          description={<MethodBadge op={op} />}
          confirmLabel="Run"
          onConfirm={() => {
            if (!submit()) throw new Error("invalid");
          }}
        />
      ) : null}
    </OperationCard>
  );
}

/* ---------- Results ---------- */

/** Shows a response: objects as a definition list, anything else as JSON. */
export function ResultView({ value }: { value: unknown }) {
  if (value && typeof value === "object" && !Array.isArray(value)) {
    const entries = Object.entries(value as Record<string, unknown>);
    const simple = entries.every(([, v]) => v === null || typeof v !== "object" || (Array.isArray(v) && v.every((x) => typeof x !== "object")));
    if (simple && entries.length > 0) {
      return (
        <dl className="ob-schema-dl">
          {entries.map(([k, v]) => (
            <div key={k}>
              <dt>{humanize(k)}</dt>
              <dd>{renderScalar(k, v)}</dd>
            </div>
          ))}
        </dl>
      );
    }
  }
  return (
    <div className="ob-schema-json">
      <Button
        variant="ghost"
        size="icon-sm"
        className="ob-schema-json-copy"
        aria-label="Copy JSON"
        onClick={() => void copyText(JSON.stringify(value, null, 2)).then((ok) => ok && toast("Copied"))}
      >
        <CopyIcon />
      </Button>
      <pre tabIndex={0}>{JSON.stringify(value, null, 2)}</pre>
    </div>
  );
}

function renderScalar(key: string, value: unknown): ReactNode {
  if (value === null || value === undefined) return <span className="ob-muted">—</span>;
  if (typeof value === "boolean") return value ? <Badge variant="success">Yes</Badge> : <Badge variant="outline">No</Badge>;
  if (Array.isArray(value)) return value.length ? value.map(String).join(", ") : <span className="ob-muted">None</span>;
  const text = String(value);
  if (/_at$|At$/.test(key) && !Number.isNaN(Date.parse(text))) {
    return (
      <time dateTime={text} title={text}>
        {formatDateTime(text)} <span className="ob-muted">({formatRelative(text)})</span>
      </time>
    );
  }
  if (key === "id" || key.endsWith("_id") || key === "secret" || key === "token") return <code className="ob-schema-code">{text}</code>;
  return text;
}
