import type { Discount, Grant, Plan, Price } from "@contracts/identity/v1/types";
import { defineFeature, errorMessage, errorStatus, formatDate, formatUsd, useMutation, useQuery, useQueryClient } from "@overbuilt/runtime";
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
  Field,
  Input,
  Select,
  Skeleton,
  Switch,
  Textarea,
  toast,
} from "@overbuilt/ui";
import { useState, type FormEvent, type ReactNode } from "react";
import { billingAdmin } from "../../api";
import { PageBody, PageHeader } from "../../components/page";
import "./plan-admin.css";

/* Changing what's for sale and giving plans away. The API checks who's asking. */

const KEY = ["identity", "plan-admin"];
const PER: Record<string, string> = { month: "a month", year: "a year", once: "once" };

/** Runs a change, reloads everything here (and the plan page), and says how it went. */
function useChange<T>(fn: (vars: T) => Promise<unknown>, done: string, onSuccess?: () => void) {
  return useMutation(fn, {
    invalidates: [KEY, ["identity", "plans"], ["identity", "plan"]],
    onSuccess: () => {
      toast.success(done);
      onSuccess?.();
    },
    onError: (err) => toast.error("That didn't work", errorMessage(err)),
  });
}

/** The end of a day picked in a date field, or none. */
const endOf = (day: string) => (day ? new Date(`${day}T23:59:59`).toISOString() : null);

function PlanAdminPage() {
  const all = useQuery(KEY, async () => {
    const [plans, discounts, grants] = await Promise.all([billingAdmin.listAllPlans({}), billingAdmin.listDiscounts({}), billingAdmin.listGrants({})]);
    return { plans: plans.plans ?? [], discounts: discounts.discounts ?? [], grants: grants.grants ?? [] };
  });
  let content: ReactNode;
  if (all.isError) {
    const denied = errorStatus(all.error) === 403;
    content = (
      <Alert
        variant={denied ? "default" : "destructive"}
        title={denied ? "This page is for billing admins" : "Couldn't load the plans"}
        action={
          denied ? undefined : (
            <Button size="sm" variant="outline" onClick={() => void all.refetch()}>
              Retry
            </Button>
          )
        }
      >
        {denied ? "Your account isn't one." : errorMessage(all.error)}
      </Alert>
    );
  } else if (!all.data) {
    content = <Skeleton width="100%" height="12rem" />;
  } else {
    const { plans, discounts, grants } = all.data;
    const paid = plans.filter((plan) => plan.id !== "free");
    content = (
      <>
        <Grants grants={grants} plans={paid} />
        {plans.map((plan) => (
          <PlanCard key={plan.id} plan={plan} />
        ))}
        <Discounts discounts={discounts} prices={paid.flatMap((plan) => plan.prices ?? [])} />
        <NewPlan position={Math.max(0, ...plans.map((plan) => plan.position ?? 0)) + 10} />
      </>
    );
  }
  return (
    <>
      <PageHeader title="Plans and gifts" description="Changes show on the home page right away." />
      <PageBody width="narrow" settings>
        {content}
      </PageBody>
    </>
  );
}

function Grants({ grants, plans }: { grants: Grant[]; plans: Plan[] }) {
  const [email, setEmail] = useState("");
  const [planId, setPlanId] = useState(plans[0]?.id ?? "");
  const [until, setUntil] = useState("");
  const [note, setNote] = useState("");
  const [revoking, setRevoking] = useState<Grant | null>(null);
  const give = useChange(
    () => billingAdmin.addGrant({ email: email.trim(), planId, note: note.trim(), expiresAt: endOf(until) }),
    until ? "Plan given" : "Plan given for life",
    () => {
      setEmail("");
      setNote("");
      setUntil("");
    },
  );
  const revoke = useChange((id: string) => billingAdmin.revokeGrant({ id }), "Gift taken back");
  const nameOf = (id?: string) => plans.find((plan) => plan.id === id)?.name ?? id;
  return (
    <Card>
      <form
        onSubmit={(e: FormEvent) => {
          e.preventDefault();
          give.mutate(undefined);
        }}
      >
        <CardHeader>
          <CardTitle as="h2">Give a plan away</CardTitle>
          <CardDescription>For life, unless you pick an end date. If they're paying, their subscription stops renewing.</CardDescription>
        </CardHeader>
        <CardContent>
          <div className="plan-admin-grid">
            <Field label="Their email">
              <Input type="email" required value={email} onChange={(e) => setEmail(e.currentTarget.value)} placeholder="friend@example.com" />
            </Field>
            <Field label="Plan">
              <Select value={planId} onChange={(e) => setPlanId(e.currentTarget.value)} options={plans.map((plan) => ({ value: plan.id ?? "", label: plan.name ?? "" }))} />
            </Field>
            <Field label="Until" optional>
              <Input type="date" value={until} onChange={(e) => setUntil(e.currentTarget.value)} />
            </Field>
            <Field label="Note to yourself" optional>
              <Input maxLength={200} value={note} onChange={(e) => setNote(e.currentTarget.value)} placeholder="Early friend" />
            </Field>
          </div>
          {grants.length > 0 ? (
            <ul className="plan-admin-list">
              {grants.map((grant) => (
                <li key={grant.id}>
                  <span>
                    <strong>{grant.displayName}</strong> <span className="muted">{grant.email}</span>
                    <br />
                    <span className="muted">
                      {nameOf(grant.planId)} {grant.expiresAt ? `until ${formatDate(grant.expiresAt)}` : "for life"}
                      {grant.note ? `. ${grant.note}` : ""}
                    </span>
                  </span>
                  <Button size="sm" variant="ghost" onClick={() => setRevoking(grant)}>
                    Take back
                  </Button>
                </li>
              ))}
            </ul>
          ) : null}
        </CardContent>
        <CardFooter align="end">
          <Button type="submit" size="sm" loading={give.isPending} disabled={!email.trim() || !planId}>
            {until ? "Give it" : "Give it for life"}
          </Button>
        </CardFooter>
      </form>
      <ConfirmDialog
        open={revoking !== null}
        onOpenChange={(open) => !open && setRevoking(null)}
        title={`Take ${nameOf(revoking?.planId)} back from ${revoking?.displayName}?`}
        description="They move to Free right away, unless they also pay."
        confirmLabel="Take it back"
        onConfirm={() => (revoking?.id ? revoke.mutateAsync(revoking.id) : undefined)}
      />
    </Card>
  );
}

const lines = (text: string) =>
  text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);

function PlanCard({ plan }: { plan: Plan }) {
  const [name, setName] = useState(plan.name ?? "");
  const [tagline, setTagline] = useState(plan.tagline ?? "");
  const [highlights, setHighlights] = useState((plan.highlights ?? []).join("\n"));
  const [entitlements, setEntitlements] = useState((plan.entitlements ?? []).join(", "));
  const [published, setPublished] = useState(plan.published ?? false);
  const save = useChange(
    () =>
      billingAdmin.savePlan({
        id: plan.id ?? "",
        name: name.trim(),
        tagline: tagline.trim(),
        highlights: lines(highlights),
        entitlements: lines(entitlements.replaceAll(",", "\n")),
        position: plan.position ?? 0,
        published,
      }),
    `${name} saved`,
  );
  const publish = useChange((price: Price) => billingAdmin.publishPrice({ id: price.id ?? "", published: !price.published }), "Price changed");
  return (
    <Card>
      <CardHeader actions={<Badge variant={plan.published ? "success" : "secondary"}>{plan.published ? "On the home page" : "Hidden"}</Badge>}>
        <CardTitle as="h2">{plan.name}</CardTitle>
        <CardDescription>
          Plan ID <code>{plan.id}</code>
        </CardDescription>
      </CardHeader>
      <CardContent>
        <div className="plan-admin-grid">
          <Field label="Name">
            <Input value={name} maxLength={40} onChange={(e) => setName(e.currentTarget.value)} />
          </Field>
          <Field label="Tagline">
            <Input value={tagline} maxLength={200} onChange={(e) => setTagline(e.currentTarget.value)} />
          </Field>
        </div>
        <Field label="What's in it" hint="One per line, as shown on the home page.">
          <Textarea rows={6} value={highlights} onChange={(e) => setHighlights(e.currentTarget.value)} />
        </Field>
        <Field label="What it unlocks" hint="webhooks, automations, agent_analytics">
          <Input value={entitlements} onChange={(e) => setEntitlements(e.currentTarget.value)} />
        </Field>
        <Switch label="Show on the home page" checked={published} onCheckedChange={setPublished} />
        {plan.id === "free" ? null : (
          <div>
            <h3 className="plan-admin-heading">Prices</h3>
            <ul className="plan-admin-list">
              {(plan.prices ?? []).map((price) => (
                <li key={price.id}>
                  <span>
                    <strong>
                      {formatUsd(price.amountCents ?? 0)} {PER[price.interval ?? "month"]}
                    </strong>
                    {price.discount ? <span className="muted"> now {formatUsd(price.currentAmountCents ?? 0)}</span> : null}
                    <br />
                    <code>{price.id}</code>
                  </span>
                  <Button size="sm" variant="outline" disabled={publish.isPending} onClick={() => publish.mutate(price)}>
                    {price.published ? "Stop selling" : "Sell"}
                  </Button>
                </li>
              ))}
            </ul>
            <NewPrice planId={plan.id ?? ""} />
          </div>
        )}
      </CardContent>
      <CardFooter align="end">
        <Button size="sm" loading={save.isPending} onClick={() => save.mutate(undefined)}>
          Save {plan.name}
        </Button>
      </CardFooter>
    </Card>
  );
}

function NewPrice({ planId }: { planId: string }) {
  const [id, setId] = useState("");
  const [amount, setAmount] = useState("");
  const [interval, setInterval] = useState("month");
  const cents = Math.round(Number(amount) * 100);
  const add = useChange(
    () => billingAdmin.addPrice({ id: id.trim(), planId, amountCents: cents, interval: interval as "month" | "year" | "once", published: false }),
    "Price added. Press Sell when it's ready.",
    () => {
      setId("");
      setAmount("");
    },
  );
  return (
    <form
      className="plan-admin-row"
      onSubmit={(e) => {
        e.preventDefault();
        add.mutate(undefined);
      }}
    >
      <Field label="New price ID">
        <Input value={id} onChange={(e) => setId(e.currentTarget.value)} placeholder={`${planId}_yearly`} pattern="[a-z0-9][a-z0-9_]+" title="Lower-case letters, digits and underscores" required />
      </Field>
      <Field label="Dollars">
        <Input type="number" min={1} max={10000} step="0.01" value={amount} onChange={(e) => setAmount(e.currentTarget.value)} required />
      </Field>
      <Field label="Paid">
        <Select
          value={interval}
          onChange={(e) => setInterval(e.currentTarget.value)}
          options={[
            { value: "month", label: "Monthly" },
            { value: "year", label: "Yearly" },
            { value: "once", label: "Once" },
          ]}
        />
      </Field>
      <Button type="submit" variant="outline" loading={add.isPending}>
        Add
      </Button>
    </form>
  );
}

function Discounts({ discounts, prices }: { discounts: Discount[]; prices: Price[] }) {
  const [priceId, setPriceId] = useState(prices[0]?.id ?? "");
  const [percent, setPercent] = useState("");
  const [label, setLabel] = useState("");
  const [until, setUntil] = useState("");
  const add = useChange(
    () => billingAdmin.addDiscount({ priceId, percentOff: Number(percent), label: label.trim(), endsAt: endOf(until) }),
    "Discount started",
    () => {
      setPercent("");
      setLabel("");
      setUntil("");
    },
  );
  const end = useChange((id: string) => billingAdmin.endDiscount({ id }), "Discount ended");
  return (
    <Card>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          add.mutate(undefined);
        }}
      >
        <CardHeader>
          <CardTitle as="h2">Discounts</CardTitle>
          <CardDescription>New subscribers pay less while it runs, and keep that price for as long as they stay.</CardDescription>
        </CardHeader>
        <CardContent>
          {discounts.length > 0 ? (
            <ul className="plan-admin-list">
              {discounts.map((discount) => (
                <li key={discount.id}>
                  <span>
                    <strong>
                      {discount.label}: {discount.percentOff}% off
                    </strong>
                    <br />
                    <span className="muted">
                      <code>{discount.priceId}</code> {discount.endsAt ? `until ${formatDate(discount.endsAt)}` : "until you end it"}
                    </span>
                  </span>
                  <Button size="sm" variant="ghost" disabled={end.isPending} onClick={() => end.mutate(discount.id ?? "")}>
                    End now
                  </Button>
                </li>
              ))}
            </ul>
          ) : null}
          <div className="plan-admin-grid">
            <Field label="Price">
              <Select value={priceId} onChange={(e) => setPriceId(e.currentTarget.value)} options={prices.map((price) => ({ value: price.id ?? "", label: price.id ?? "" }))} />
            </Field>
            <Field label="Percent off">
              <Input type="number" min={1} max={95} step={1} value={percent} onChange={(e) => setPercent(e.currentTarget.value)} required />
            </Field>
            <Field label="Label">
              <Input value={label} maxLength={60} onChange={(e) => setLabel(e.currentTarget.value)} placeholder="Launch week" required />
            </Field>
            <Field label="Last day" optional>
              <Input type="date" value={until} onChange={(e) => setUntil(e.currentTarget.value)} />
            </Field>
          </div>
        </CardContent>
        <CardFooter align="end">
          <Button type="submit" size="sm" loading={add.isPending} disabled={!priceId}>
            Start discount
          </Button>
        </CardFooter>
      </form>
    </Card>
  );
}

function NewPlan({ position }: { position: number }) {
  const [id, setId] = useState("");
  const [name, setName] = useState("");
  const add = useChange(
    () => billingAdmin.savePlan({ id: id.trim(), name: name.trim(), tagline: "Describe it here.", highlights: [], entitlements: [], position, published: false }),
    "Plan added, hidden for now",
    () => {
      setId("");
      setName("");
    },
  );
  return (
    <Card>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          add.mutate(undefined);
        }}
      >
        <CardHeader>
          <CardTitle as="h2">Add a plan</CardTitle>
          <CardDescription>It stays hidden until you fill it in and show it.</CardDescription>
        </CardHeader>
        <CardContent>
          <div className="plan-admin-grid">
            <Field label="Plan ID" hint="Can't be changed later.">
              <Input value={id} onChange={(e) => setId(e.currentTarget.value)} placeholder="team" pattern="[a-z0-9][a-z0-9_]+" title="Lower-case letters, digits and underscores" required />
            </Field>
            <Field label="Name">
              <Input value={name} maxLength={40} onChange={(e) => setName(e.currentTarget.value)} placeholder="Team" required />
            </Field>
          </div>
        </CardContent>
        <CardFooter align="end">
          <Button type="submit" size="sm" variant="outline" loading={add.isPending}>
            Add plan
          </Button>
        </CardFooter>
      </form>
    </Card>
  );
}

// Reached from the plan page, which links here for admins.
export const planAdmin = defineFeature({
  id: "plan-admin",
  routes: [{ path: "/admin/plans", component: PlanAdminPage, title: "Plans and gifts" }],
});
