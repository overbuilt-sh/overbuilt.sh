import type { Plan, Price } from "@contracts/identity/v1/types";
import { formatDate, formatUsd } from "@overbuilt/runtime";
import { useEffect, useState } from "react";
import { PLAN_URL, SIGN_UP_URL } from "../../links";

export const PRICING_ID = "pricing";

const PER: Record<string, string> = { month: "/ month", year: "/ year", once: "once" };
const EVERY: Record<string, string> = { month: "Monthly", year: "Yearly", once: "Once" };

/**
 * The plans, prices and sales as they are in the database. With none published,
 * or if they can't be loaded, the page simply goes without.
 */
export function Pricing({ load }: { load: () => Promise<Plan[]> }) {
  const [plans, setPlans] = useState<Plan[]>([]);
  useEffect(() => {
    let gone = false;
    load().then(
      (found) => {
        if (gone) return;
        setPlans(found);
      },
      () => undefined,
    );
    return () => {
      gone = true;
    };
  }, [load]);
  // It arrives after the browser looked for /#pricing.
  useEffect(() => {
    if (plans.length > 0 && window.location.hash === `#${PRICING_ID}`) document.getElementById(PRICING_ID)?.scrollIntoView();
  }, [plans]);

  if (plans.length === 0) return null;
  return (
    <section className="www-pricing" id={PRICING_ID} aria-labelledby="pricing-title">
      <div className="www-pricing-head">
        <h2 id="pricing-title">Free forever. Pro by choice.</h2>
        <p>Everything you need is free. Pro does more of the work for you.</p>
      </div>
      <ul className="www-plans">
        {plans.map((plan) => (
          <PlanCard key={plan.id} plan={plan} />
        ))}
      </ul>
      <p className="www-pricing-note">No ads. No task limits. No nonsense.</p>
    </section>
  );
}

function PlanCard({ plan }: { plan: Plan }) {
  const prices = plan.prices ?? [];
  const [chosen, setChosen] = useState(0);
  const price: Price | undefined = prices[chosen] ?? prices[0];
  const sale = price?.discount;
  const ends = sale?.endsAt ? ` until ${formatDate(sale.endsAt)}` : "";
  return (
    <li className="www-plan" data-paid={price ? true : undefined}>
      <h3>{plan.name}</h3>
      <p className="www-plan-price">
        {price && sale ? (
          <s>
            <span className="www-visually-hidden">Usually </span>
            {formatUsd(price.amountCents ?? 0)}
          </s>
        ) : null}
        <strong>{formatUsd(price?.currentAmountCents ?? 0)}</strong>
        <span>{price ? PER[price.interval ?? "month"] : "/ forever"}</span>
      </p>
      {sale ? (
        <p className="www-plan-sale">
          {sale.label}: {sale.percentOff}% off{ends}, and it stays that price for you.
        </p>
      ) : null}
      {prices.length > 1 ? (
        <div className="www-plan-choice" role="group" aria-label={`How to pay for ${plan.name}`}>
          {prices.map((option, i) => (
            <button key={option.id} type="button" aria-pressed={option === price} onClick={() => setChosen(i)}>
              {EVERY[option.interval ?? "month"]}
            </button>
          ))}
        </div>
      ) : null}
      <p className="www-plan-tagline">{plan.tagline}</p>
      <ul className="www-plan-highlights">
        {(plan.highlights ?? []).map((line) => (
          <li key={line}>{line}</li>
        ))}
      </ul>
      <a className={price ? "www-button" : "www-button www-button-quiet"} href={price ? `${PLAN_URL}?price=${encodeURIComponent(price.id ?? "")}` : SIGN_UP_URL}>
        {price ? `Get ${plan.name}` : "Start free"}
      </a>
      <p className="www-plan-small">{price ? (price.interval === "once" ? "Pay once, keep it." : "Cancel any time.") : "No card needed."}</p>
    </li>
  );
}
