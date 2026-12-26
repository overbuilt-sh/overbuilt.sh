-- What people can buy, what they bought, and what they were given.
--
-- A plan is what you get; a price is one way to pay for it. To change a price,
-- add another and unpublish the old one: whoever is on it keeps it.

CREATE TABLE plans (
    id text PRIMARY KEY CHECK (id ~ '^[a-z0-9][a-z0-9_]{1,39}$'),
    name text NOT NULL,
    tagline text NOT NULL,
    highlights text[] NOT NULL,          -- the lines on the pricing cards
    entitlements text[] NOT NULL,        -- what it unlocks, by the names services check
    position integer NOT NULL,           -- order of the cards; a higher plan includes more
    published boolean NOT NULL
);

CREATE TABLE plan_prices (
    id text PRIMARY KEY CHECK (id ~ '^[a-z0-9][a-z0-9_]{1,39}$'),
    plan_id text NOT NULL REFERENCES plans (id),
    amount_cents integer NOT NULL CHECK (amount_cents >= 100),   -- US dollars
    interval text NOT NULL CHECK (interval IN ('month', 'year', 'once')),
    published boolean NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

-- A sale: while it runs, new subscribers pay less, for as long as they stay.
CREATE TABLE plan_discounts (
    id uuid PRIMARY KEY,
    price_id text NOT NULL REFERENCES plan_prices (id),
    percent_off integer NOT NULL CHECK (percent_off BETWEEN 1 AND 95),
    label text NOT NULL,
    starts_at timestamptz NOT NULL,
    ends_at timestamptz,
    CHECK (ends_at IS NULL OR ends_at > starts_at)
);
CREATE INDEX plan_discounts_by_price ON plan_discounts (price_id);

-- A Whop membership, as Whop last described it.
CREATE TABLE subscriptions (
    membership_id text PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id),
    price_id text NOT NULL REFERENCES plan_prices (id),
    status text NOT NULL,
    amount_cents integer,                -- what a renewal costs them
    current_period_end timestamptz,
    cancel_at_period_end boolean NOT NULL,
    manage_url text,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL      -- Whop's, so late news can't undo newer
);
CREATE INDEX subscriptions_by_user ON subscriptions (user_id);

-- A plan someone has without paying. No expiry is for life.
CREATE TABLE plan_grants (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id),
    plan_id text NOT NULL REFERENCES plans (id),
    note text NOT NULL,
    granted_by uuid NOT NULL REFERENCES users (id),
    granted_at timestamptz NOT NULL,
    expires_at timestamptz,
    revoked_at timestamptz
);
CREATE INDEX plan_grants_by_user ON plan_grants (user_id);

-- Who may change all of the above in the app. Added by hand.
CREATE TABLE billing_admins (user_id uuid PRIMARY KEY REFERENCES users (id));

-- Unpublished, so nothing shows until it's all ready to sell.
INSERT INTO plans (id, name, tagline, highlights, entitlements, position, published) VALUES
    ('free', 'Free', 'Everything you need to get work done.',
     ARRAY['Unlimited tasks and projects', 'Unlimited agents over MCP', 'Agents claim tasks, so they never collide',
           'Task dependencies', 'Complete activity history', 'API access'],
     ARRAY[]::text[], 0, false),
    ('pro', 'Pro', 'For those who want to automate more.',
     ARRAY['Everything in Free', 'Automations: when something happens, do the next step',
           'Webhooks to wake your agents and other tools', 'See what each agent gets done', 'Keep Overbuilt independent'],
     ARRAY['webhooks', 'automations', 'agent_analytics'], 10, false);
INSERT INTO plan_prices (id, plan_id, amount_cents, interval, published) VALUES ('pro_monthly', 'pro', 500, 'month', false);
