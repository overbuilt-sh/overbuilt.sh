import { joinWaitlist } from "../features/early-access/api";
import { EarlyAccess } from "../features/early-access/EarlyAccess";
import { Machine } from "../features/machine/Machine";
import { loadPlans } from "../features/pricing/api";
import { Pricing } from "../features/pricing/Pricing";
import { Tasks } from "../features/tasks/Tasks";
import { mount } from "./mount";

mount(
  "home",
  <>
    <section className="www-hero" aria-label="Overbuilt">
      <h1>
        Simple problems.
        <br />
        <span>Unreasonable engineering.</span>
      </h1>
    </section>
    <Machine />
    <Tasks />
    <Pricing load={loadPlans} />
    <EarlyAccess join={joinWaitlist} />
  </>,
);
