import type { CreatedApiToken, Permission } from "@contracts/identity/v1/types";
import { Link, errorMessage, formatDateTime, navigate, runtimeConfig, useMutation, useQuery } from "@overbuilt/runtime";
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
  Checkbox,
  CheckCircleIcon,
  ChevronRightIcon,
  CopyField,
  Field,
  Input,
  PlusIcon,
  Select,
  Skeleton,
  TrashIcon,
  XIcon,
  buttonProps,
} from "@overbuilt/ui";
import { useId, useMemo, useState, type FormEvent } from "react";
import { tokens } from "../../api";
import { PageBody, PageHeader } from "../../components/page";
import {
  EXPIRY_PRESETS,
  RESOURCE_ID,
  expiryDate,
  groupPermissions,
  resourceTypes,
  toPolicies,
  validateDraft,
  type DraftErrors,
  type ExpiryPreset,
  type PermissionGroup,
  type PolicyDraft,
} from "./policy";
import { PERMISSIONS_KEY, TOKENS_KEY } from "./TokensPage";

let nextKey = 1;
const newPolicy = (): PolicyDraft => ({ key: nextKey++, permissions: [], scope: "all", resources: [] });

export function CreateTokenPage() {
  const catalog = useQuery(PERMISSIONS_KEY, () => tokens.listPermissions({}), { staleTime: 5 * 60_000 });
  const [created, setCreated] = useState<CreatedApiToken | null>(null);

  if (created) return <TokenCreated created={created} />;

  return (
    <>
      <PageHeader
        title={
          <>
            <Link to="/tokens" className="page-crumb">
              API tokens
            </Link>
            <ChevronRightIcon className="page-crumb-sep" />
            New token
          </>
        }
       description="Choose what the token may do and for how long. You'll see the secret once, right after creating it." />
      <PageBody width="narrow" settings>
      {catalog.isLoading ? (
        <Card>
          <CardContent style={{ display: "grid", gap: "1rem" }}>
            <Skeleton width="30%" />
            <Skeleton height="2.25rem" />
            <Skeleton width="50%" />
            <Skeleton height="6rem" />
          </CardContent>
        </Card>
      ) : catalog.isError ? (
        <Alert
          variant="destructive"
          title="Couldn't load the permissions"
          action={
            <Button size="sm" variant="outline" onClick={() => void catalog.refetch()}>
              Retry
            </Button>
          }
        >
          {errorMessage(catalog.error)}
        </Alert>
      ) : (
        <TokenForm permissions={catalog.data?.permissions ?? []} onCreated={setCreated} />
      )}
      </PageBody>
    </>
  );
}

function TokenForm({ permissions, onCreated }: { permissions: Permission[]; onCreated: (t: CreatedApiToken) => void }) {
  const groups = useMemo(() => groupPermissions(permissions), [permissions]);
  const [name, setName] = useState("");
  const [policies, setPolicies] = useState<PolicyDraft[]>(() => [newPolicy()]);
  const [preset, setPreset] = useState<ExpiryPreset>("30");
  const [custom, setCustom] = useState("");
  // Errors appear after the first submit, then update live as the form is fixed.
  const [submitted, setSubmitted] = useState(false);
  const errors: DraftErrors | null = submitted ? validateDraft(name, policies, preset, custom) : null;
  const create = useMutation(
    () => {
      const expires = expiryDate(preset, custom);
      return tokens.createToken({ name: name.trim(), policies: toPolicies(policies), expiresAt: expires ? expires.toISOString() : null });
    },
    { invalidates: [TOKENS_KEY, ["api", "identity"]], onSuccess: onCreated },
  );

  const onSubmit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const form = e.currentTarget;
    const found = validateDraft(name, policies, preset, custom);
    setSubmitted(true);
    if (found) {
      requestAnimationFrame(() => form.querySelector<HTMLElement>('[aria-invalid="true"], [data-error="true"] input')?.focus());
      return;
    }
    create.mutate();
  };

  const update = (key: number, next: Partial<PolicyDraft>) => setPolicies((list) => list.map((p) => (p.key === key ? { ...p, ...next } : p)));
  const expiry = expiryDate(preset, custom);

  return (
    <form onSubmit={onSubmit} noValidate className="tokens-form">
      <Card>
        <CardHeader>
          <CardTitle as="h2">Name</CardTitle>
          <CardDescription>Something that tells you where it's used, like “GitHub Actions” or “Claude”.</CardDescription>
        </CardHeader>
        <CardContent>
          <Field label="Token name" error={errors?.name}>
            <Input value={name} onChange={(e) => setName(e.currentTarget.value)} maxLength={80} autoFocus style={{ maxWidth: "24rem" }} />
          </Field>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle as="h2">Permissions</CardTitle>
          <CardDescription>Each policy grants permissions on all resources or on specific ones. A token can have several.</CardDescription>
        </CardHeader>
        <CardContent className="tokens-policies">
          {policies.map((policy, index) => (
            <PolicyEditor
              key={policy.key}
              index={index}
              policy={policy}
              groups={groups}
              errors={errors?.policies[policy.key]}
              onChange={(next) => update(policy.key, next)}
              onRemove={policies.length > 1 ? () => setPolicies((list) => list.filter((p) => p.key !== policy.key)) : undefined}
            />
          ))}
          {policies.length < 20 ? (
            <div>
              <Button variant="outline" size="sm" onClick={() => setPolicies((list) => [...list, newPolicy()])}>
                <PlusIcon />
                Add another policy
              </Button>
            </div>
          ) : null}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle as="h2">Expiration</CardTitle>
          <CardDescription>Short-lived tokens limit the damage if one leaks.</CardDescription>
        </CardHeader>
        <CardContent className="tokens-expiry">
          <Field label="Expires after">
            <Select value={preset} onChange={(e) => setPreset(e.currentTarget.value as ExpiryPreset)} options={EXPIRY_PRESETS} />
          </Field>
          {preset === "custom" ? (
            <Field label="Expires at" error={errors?.expiry} hint={errors?.expiry ? undefined : "In your local time."}>
              <Input type="datetime-local" value={custom} onChange={(e) => setCustom(e.currentTarget.value)} />
            </Field>
          ) : null}
        </CardContent>
        <CardFooter align="between">
          <span className="muted" style={{ fontSize: "var(--text-sm)" }} aria-live="polite">
            {preset === "never" ? (
              "This token never expires. Revoke it when you no longer need it."
            ) : expiry ? (
              <>
                Expires <strong style={{ color: "var(--foreground)" }}>{formatDateTime(expiry)}</strong>
              </>
            ) : (
              "Pick when it expires."
            )}
          </span>
        </CardFooter>
      </Card>

      {create.error ? (
        <Alert variant="destructive" title="Couldn't create the token">
          {errorMessage(create.error)}
        </Alert>
      ) : null}

      <div className="tokens-actions">
        <Link to="/tokens" {...buttonProps({ variant: "outline" })}>
          Cancel
        </Link>
        <Button type="submit" loading={create.isPending}>
          Create token
        </Button>
      </div>
    </form>
  );
}

function PolicyEditor({
  index,
  policy,
  groups,
  errors,
  onChange,
  onRemove,
}: {
  index: number;
  policy: PolicyDraft;
  groups: PermissionGroup[];
  errors: { permissions?: string; resources?: string } | undefined;
  onChange: (next: Partial<PolicyDraft>) => void;
  onRemove: (() => void) | undefined;
}) {
  const id = useId();
  const selected = new Set(policy.permissions);
  const toggle = (permId: string, on: boolean) =>
    onChange({ permissions: on ? [...policy.permissions, permId] : policy.permissions.filter((p) => p !== permId) });

  return (
    <fieldset className="tokens-policy" aria-labelledby={`${id}-legend`}>
      <div className="tokens-policy-head">
        <legend id={`${id}-legend`}>Policy {index + 1}</legend>
        {onRemove ? (
          <Button variant="ghost" size="icon-sm" aria-label={`Remove policy ${index + 1}`} onClick={onRemove}>
            <TrashIcon />
          </Button>
        ) : null}
      </div>

      <div className="tokens-perm-groups" data-error={errors?.permissions ? "true" : undefined}>
        {groups.map((group) => {
          const ids = group.permissions.map((p) => p.id ?? "");
          const all = ids.every((pid) => selected.has(pid));
          return (
            <div key={group.service} className="tokens-perm-group" role="group" aria-labelledby={`${id}-${group.service}`}>
              <div className="tokens-perm-group-head">
                <span id={`${id}-${group.service}`}>{group.label}</span>
                <Button
                  variant="link"
                  size="sm"
                  onClick={() =>
                    onChange({
                      permissions: all ? policy.permissions.filter((p) => !ids.includes(p)) : [...new Set([...policy.permissions, ...ids])],
                    })
                  }
                >
                  {all ? "Deselect all" : "Select all"}
                </Button>
              </div>
              <div className="tokens-perm-list">
                {group.permissions.map((p) => (
                  <Checkbox
                    key={p.id}
                    label={p.name}
                    description={p.description}
                    checked={selected.has(p.id ?? "")}
                    onChange={(e) => toggle(p.id ?? "", e.currentTarget.checked)}
                    aria-invalid={errors?.permissions ? true : undefined}
                  />
                ))}
              </div>
            </div>
          );
        })}
        {errors?.permissions ? (
          <p className="ob-field-error" role="alert">
            {errors.permissions}
          </p>
        ) : null}
      </div>

      <ResourcePicker policy={policy} errors={errors} onChange={onChange} />
    </fieldset>
  );
}

function ResourcePicker({
  policy,
  errors,
  onChange,
}: {
  policy: PolicyDraft;
  errors: { resources?: string } | undefined;
  onChange: (next: Partial<PolicyDraft>) => void;
}) {
  const id = useId();
  const types = resourceTypes(policy.permissions);
  const [type, setType] = useState("");
  const [value, setValue] = useState("");
  const [inputError, setInputError] = useState<string | undefined>();
  const activeType = types.includes(type) ? type : (types[0] ?? "");

  const add = () => {
    const raw = value.trim();
    if (!raw) return;
    const resource = raw.includes(":") ? raw : `${activeType}:${raw}`;
    if (!RESOURCE_ID.test(resource)) {
      setInputError(`Use an id like ${activeType || "tasks.project"}:0193abcd. Letters, digits, - and _ only.`);
      return;
    }
    setInputError(undefined);
    if (!policy.resources.includes(resource)) onChange({ resources: [...policy.resources, resource] });
    setValue("");
  };

  return (
    <div className="tokens-resources">
      <div role="radiogroup" aria-labelledby={`${id}-label`} className="tokens-scope">
        <span id={`${id}-label`} className="ob-label">
          Resources
        </span>
        <div className="tokens-scope-options">
          <label className="tokens-scope-option">
            <input type="radio" name={`${id}-scope`} checked={policy.scope === "all"} onChange={() => onChange({ scope: "all" })} />
            <span>
              <strong>All resources</strong>
              <span>Everything these permissions cover, now and later.</span>
            </span>
          </label>
          <label className="tokens-scope-option">
            <input type="radio" name={`${id}-scope`} checked={policy.scope === "specific"} onChange={() => onChange({ scope: "specific" })} />
            <span>
              <strong>Specific resources</strong>
              <span>Only the projects or items you list.</span>
            </span>
          </label>
        </div>
      </div>

      {policy.scope === "specific" ? (
        <div className="tokens-specific" data-error={errors?.resources ? "true" : undefined}>
          <div className="tokens-specific-row">
            {types.length > 1 ? (
              <Select aria-label="Resource type" value={activeType} onChange={(e) => setType(e.currentTarget.value)} options={types.map((t) => ({ value: t, label: t }))} />
            ) : null}
            <Input
              aria-label="Resource ID"
              placeholder={types.length > 1 ? "ID, e.g. 0193abcd" : activeType ? `${activeType} ID, e.g. 0193abcd` : "tasks.project:<id>"}
              value={value}
              onChange={(e) => setValue(e.currentTarget.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  add();
                }
              }}
              aria-invalid={inputError || errors?.resources ? true : undefined}
              className="ob-mono"
            />
            <Button variant="secondary" onClick={add}>
              Add
            </Button>
          </div>
          {inputError ? <p className="ob-field-error">{inputError}</p> : null}
          {errors?.resources && !inputError ? (
            <p className="ob-field-error" role="alert">
              {errors.resources}
            </p>
          ) : null}
          {policy.resources.length > 0 ? (
            <ul className="tokens-resource-list" aria-label="Selected resources">
              {policy.resources.map((r) => (
                <li key={r}>
                  <code title={r}>{r}</code>
                  <Button variant="ghost" size="icon-sm" aria-label={`Remove ${r}`} onClick={() => onChange({ resources: policy.resources.filter((x) => x !== r) })}>
                    <XIcon />
                  </Button>
                </li>
              ))}
            </ul>
          ) : (
            <p className="muted" style={{ fontSize: "0.8125rem" }}>
              {types.length === 0 ? "Choose permissions first, then add the resources they apply to." : "No resources yet."}
            </p>
          )}
        </div>
      ) : null}
    </div>
  );
}

function TokenCreated({ created }: { created: CreatedApiToken }) {
  const { apiUrl } = runtimeConfig();
  const base = apiUrl || window.location.origin;
  const secret = created.secret ?? "";
  const canReadProfile = (created.token?.policies ?? []).some((p) => p.permissions?.includes("identity.profile.read"));
  const snippet = canReadProfile
    ? `curl ${base}/identity/v1/me \\\n  -H "Authorization: Bearer ${secret}"`
    : `Authorization: Bearer ${secret}`;
  return (
    <>
      <PageHeader title="Token created" description={created.token?.name} />
      <PageBody width="narrow" settings>
      <Card>
        <CardHeader actions={<Badge variant="success"><CheckCircleIcon />Active</Badge>}>
          <CardTitle as="h2">Copy your token</CardTitle>
          <CardDescription>Store it somewhere safe, like a password manager or your CI's secrets.</CardDescription>
        </CardHeader>
        <CardContent className="stack">
          <Alert variant="warning" title="You won't see this again">
            For your security we only store a hash of the token. If you lose it, revoke it and create a new one.
          </Alert>
          <Field label="Token">
            <CopyField value={secret} aria-label="API token secret" />
          </Field>
          <div className="stack" style={{ gap: "var(--space-2)" }}>
            <p className="ob-label">{canReadProfile ? "Try it" : "Send it as a bearer token"}</p>
            <pre className="tokens-snippet" tabIndex={0}>
              {snippet}
            </pre>
          </div>
        </CardContent>
        <CardFooter>
          <Button onClick={() => navigate("/tokens")}>Done</Button>
        </CardFooter>
      </Card>
      </PageBody>
    </>
  );
}
