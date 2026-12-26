import type { MyPlan, Plan, Price } from "@contracts/identity/v1/types";
import { defineFeature, errorMessage, formatDate, formatUsd, Link, useMutation, useQuery, useQueryClient, type RouteProps } from "@overbuilt/runtime";
import {
  Alert,
  Badge,
  Button,
  buttonProps,
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
  CheckIcon,
  ConfirmDialog,
  Skeleton,
  toast,
} from "@overbuilt/ui";
import { useEffect, useState } from "react";
import { billing } from "../../api";
import { PageBody, PageHeader } from "../../components/page";
import "./plan.css";

/* The plan someone has, and paying for, cancelling or resuming one. Whop takes the money. */

const PLAN_KEY = ["identity", "plan"];
const PER: Record<string, string> = { month: "a month", year: "a year", once: "once" };
/** How long to keep looking for a payment after Whop sends someone back. */
const PATIENCE_MS = 60_000;

function PlanPage({ query }: RouteProps) {
  const mine = useQuery(PLAN_KEY, () => billing.myPlan({}));
  const plans = useQuery(["identity", "plans"], () => billing.listPlans({}));
  const failed = mine.isError ? mine : plans.isError ? plans : null;
  return (
    <>
      <PageHeader title="Plan" description="One plan for every Overbuilt app." />
      <PageBody width="narrow" settings>
        {failed ? (
          <Alert
            variant="destructive"
            title="Couldn't load your plan"
            action={
              <Button size="sm" variant="outline" onClick={() => void failed.refetch()}>
                Retry
              </Button>
            }
          >
            {errorMessage(failed.error)}
          </Alert>
        ) : !mine.data || !plans.data ? (
          <Card>
            <CardContent>
              <div aria-busy="true" aria-label="Loading your plan" style={{ display: "grid", gap: "var(--space-3)", paddingTop: "var(--space-6)" }}>
                <Skeleton width="8rem" height="1.5rem" />
                <Skeleton width="16rem" />
              </div>
            </CardContent>
          </Card>
        ) : (
          <>
            {query.get("paid") ? <Arriving mine={mine.data} refetch={mine.refetch} /> : null}
            <CurrentPlan mine={mine.data} />
            <Upgrades mine={mine.data} plans={plans.data.plans ?? []} wanted={query.get("price")} />
            {mine.data.admin ? (
              <p className="muted">
                You can <Link to="/admin/plans">change plans and give them away</Link>.
              </p>
            ) : null}
          </>
        )}
      </PageBody>
    </>
  );
}

/** Someone just paid: their plan arrives when Whop tells us, usually within seconds. */
function Arriving({ mine, refetch }: { mine: MyPlan; refetch: () => Promise<unknown> }) {
  const arrived = Boolean(mine.subscription);
  const [waiting, setWaiting] = useState(true);
  useEffect(() => {
    if (arrived || !waiting) return;
    const every = setInterval(() => void refetch(), 2_000);
    const stop = setTimeout(() => setWaiting(false), PATIENCE_MS);
    return () => {
      clearInterval(every);
      clearTimeout(stop);
    };
  }, [arrived, waiting, refetch]);
  if (arrived) {
    return (
      <Alert variant="success" title={`You're on ${mine.planName}`}>
        Thank you for keeping Overbuilt independent.
      </Alert>
    );
  }
  return (
    <Alert title={waiting ? "Finishing up your payment" : "This is taking longer than usual"}>
      {waiting ? "Your plan shows here in a few seconds." : "If you paid, your plan will show here as soon as it's confirmed. You won't need to pay again."}
    </Alert>
  );
}

function describe(mine: MyPlan): string {
  const sub = mine.subscription;
  if (mine.granted) return mine.grantedUntil ? `A gift from us, until ${formatDate(mine.grantedUntil)}.` : "Yours for life, a gift from us.";
  if (!sub) return "Free forever. No card needed.";
  if (sub.interval === "once") return "Paid once, yours to keep.";
  const cost = sub.amountCents != null ? `${formatUsd(sub.amountCents)} ${PER[sub.interval ?? "month"]}` : "";
  if (!sub.currentPeriodEnd) return cost;
  const when = formatDate(sub.currentPeriodEnd);
  return sub.cancelAtPeriodEnd ? `Cancelled. You have it until ${when}.` : `${cost}. Renews ${when}.`;
}

function CurrentPlan({ mine }: { mine: MyPlan }) {
  const queryClient = useQueryClient();
  const [cancelling, setCancelling] = useState(false);
  const renewal = useMutation((renew: boolean) => billing.setRenewal({ renew }), {
    onSuccess: (next) => {
      queryClient.setData(PLAN_KEY, next);
      if (next.subscription?.cancelAtPeriodEnd) toast.success("Cancelled", "You won't be charged again.");
      else toast.success("Your plan will renew");
    },
    onError: (err) => toast.error("Couldn't change your subscription", errorMessage(err)),
  });
  const sub = mine.subscription;
  const renews = sub && sub.interval !== "once";
  return (
    <Card>
      <CardHeader
        actions={
          sub?.status === "past_due" ? <Badge variant="warning">Payment failed</Badge> : mine.granted ? <Badge variant="success">Gift</Badge> : undefined
        }
      >
        <CardTitle as="h2">{mine.planName}</CardTitle>
        <CardDescription>{describe(mine)}</CardDescription>
      </CardHeader>
      {sub?.status === "past_due" ? (
        <CardContent>
          <Alert variant="warning" title="Your last payment didn't go through">
            We're still trying. Update your card to keep {mine.planName}.
          </Alert>
        </CardContent>
      ) : null}
      {sub ? (
        <CardFooter>
          {sub.manageUrl ? (
            <a {...buttonProps({ variant: "outline", size: "sm" })} href={sub.manageUrl} target="_blank" rel="noreferrer noopener">
              Card and receipts
            </a>
          ) : null}
          {renews && sub.cancelAtPeriodEnd && !mine.granted ? (
            <Button size="sm" loading={renewal.isPending} onClick={() => renewal.mutate(true)}>
              Keep {mine.planName}
            </Button>
          ) : null}
          {renews && !sub.cancelAtPeriodEnd ? (
            <Button size="sm" variant="ghost" onClick={() => setCancelling(true)}>
              Cancel subscription
            </Button>
          ) : null}
        </CardFooter>
      ) : null}
      <ConfirmDialog
        open={cancelling}
        onOpenChange={setCancelling}
        title={`Cancel ${mine.planName}?`}
        description={`You keep it${sub?.currentPeriodEnd ? ` until ${formatDate(sub.currentPeriodEnd)}` : " until the end of what you've paid for"}, then move to Free. Your tasks stay as they are.`}
        confirmLabel="Cancel subscription"
        cancelLabel="Keep it"
        onConfirm={() => renewal.mutateAsync(false)}
      />
    </Card>
  );
}

function Upgrades({ mine, plans, wanted }: { mine: MyPlan; plans: Plan[]; wanted: string | null }) {
  const checkout = useMutation((priceId: string) => billing.startCheckout({ priceId }), {
    onSuccess: ({ url }) => {
      if (url) window.location.assign(url);
    },
    onError: (err) => toast.error("Couldn't open the checkout", errorMessage(err)),
  });
  // A gift for life or a subscription is already the end of this road.
  if (mine.subscription || (mine.granted && !mine.grantedUntil)) return null;
  const paid = plans.filter((plan) => (plan.prices ?? []).length > 0);
  return paid.map((plan) => (
    <Card key={plan.id}>
      <CardHeader>
        <CardTitle as="h2">{plan.name}</CardTitle>
        <CardDescription>{plan.tagline}</CardDescription>
      </CardHeader>
      <CardContent>
        <ul className="plan-highlights">
          {(plan.highlights ?? []).map((line) => (
            <li key={line}>
              <CheckIcon />
              {line}
            </li>
          ))}
        </ul>
      </CardContent>
      <CardFooter align="between">
        <span className="muted plan-small">You pay on Whop. Cancel any time.</span>
        <span className="plan-prices">
          {(plan.prices ?? []).map((price) => (
            <Button
              key={price.id}
              variant={(wanted ? price.id === wanted : price === plan.prices?.[0]) ? "default" : "outline"}
              loading={checkout.isPending}
              onClick={() => checkout.mutate(price.id ?? "")}
            >
              {priceLabel(price)}
            </Button>
          ))}
        </span>
      </CardFooter>
    </Card>
  ));
}

function priceLabel(price: Price): string {
  const now = `${formatUsd(price.currentAmountCents ?? 0)} ${PER[price.interval ?? "month"]}`;
  return price.discount ? `${now} (${price.discount.percentOff}% off)` : now;
}

// Not in the navigation until something is for sale.
export const plan = defineFeature({
  id: "plan",
  routes: [{ path: "/plan", component: PlanPage, title: "Plan" }],
});
