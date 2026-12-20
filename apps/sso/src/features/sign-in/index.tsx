import { Link, defineFeature, errorMessage, errorStatus, navigate, safeReturnTo, useSearchParams, useSession } from "@overbuilt/runtime";
import {
  Alert,
  ArrowLeftIcon,
  Button,
  CodeInput,
  Field,
  Input,
  LockIcon,
  MailIcon,
  PasswordInput,
  Spinner,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
  AlertCircleIcon,
  buttonProps,
} from "@overbuilt/ui";
import { useEffect, useState, type FormEvent } from "react";
import { sessions } from "../../api";
import { AuthCard, runOnce } from "../../components/page";

/*
 * Signing in with a password, or with a six-digit code emailed to the address
 * (which creates the account if there isn't one), or with the link in that
 * email (/sign-in/verify?token=). Once the session is set, the guest guard
 * sends the visitor on to ?return_to= (if it's one of our apps) or home.
 */

const RESEND_SECONDS = 60;

function withReturnTo(path: string, returnTo: string | null) {
  return returnTo ? `${path}?return_to=${encodeURIComponent(returnTo)}` : path;
}

function returnHost(returnTo: string | null): string | null {
  if (!returnTo || returnTo.startsWith("/")) return null;
  try {
    const url = new URL(returnTo);
    return url.origin === window.location.origin ? null : url.host;
  } catch {
    return null;
  }
}

function SignInPage() {
  const query = useSearchParams();
  const returnTo = query.get("return_to");
  const [tab, setTab] = useState(query.get("method") === "code" ? "code" : "password");
  const [email, setEmail] = useState(query.get("email") ?? "");
  const host = returnHost(safeReturnTo(returnTo, ""));

  return (
    <AuthCard
      title="Sign in to Overbuilt"
      description={host ? <>to continue to <strong>{host}</strong></> : "One account for every Overbuilt app."}
      footer={
        <p className="auth-alt">
          New here? <Link to={withReturnTo("/sign-up", returnTo)}>Create an account</Link>
        </p>
      }
    >
      <Tabs value={tab} onValueChange={setTab}>
        <TabsList label="Sign-in method" block>
          <TabsTrigger value="password">
            <LockIcon />
            Password
          </TabsTrigger>
          <TabsTrigger value="code">
            <MailIcon />
            Email code
          </TabsTrigger>
        </TabsList>
        <div style={{ height: "var(--space-5)" }} />
        <TabsContent value="password">
          <PasswordForm email={email} setEmail={setEmail} />
        </TabsContent>
        <TabsContent value="code">
          <EmailCodeForm email={email} setEmail={setEmail} />
        </TabsContent>
      </Tabs>
    </AuthCard>
  );
}

function PasswordForm({ email, setEmail }: { email: string; setEmail: (v: string) => void }) {
  const session = useSession();
  const [password, setPassword] = useState("");
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const onSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    if (!email.trim() || !password) {
      setError("Enter your email and password.");
      return;
    }
    setPending(true);
    try {
      const me = await sessions.signInWithPassword({ credentials: { email: email.trim(), password } });
      session.setUser(me);
    } catch (err) {
      setError(errorStatus(err) === 401 ? "That email and password don't match. Try again, or sign in with an emailed code." : errorMessage(err));
      setPending(false);
    }
  };

  return (
    <form className="auth-form" onSubmit={onSubmit} noValidate>
      {error ? <Alert variant="destructive">{error}</Alert> : null}
      <Field label="Email">
        <Input type="email" autoComplete="username" value={email} onChange={(e) => setEmail(e.currentTarget.value)} autoFocus={!email} required />
      </Field>
      <Field
        label="Password"
        labelAside={
          <Link to={`/reset-password${email ? `?email=${encodeURIComponent(email)}` : ""}`} className="text-link-quiet">
            Forgot password?
          </Link>
        }
      >
        <PasswordInput autoComplete="current-password" value={password} onChange={(e) => setPassword(e.currentTarget.value)} autoFocus={Boolean(email)} required />
      </Field>
      <Button type="submit" block loading={pending}>
        Sign in
      </Button>
    </form>
  );
}

function EmailCodeForm({ email, setEmail }: { email: string; setEmail: (v: string) => void }) {
  const session = useSession();
  const [step, setStep] = useState<"email" | "code">("email");
  const [code, setCode] = useState("");
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [cooldown, setCooldown] = useState(0);

  useEffect(() => {
    if (cooldown <= 0) return;
    const t = setTimeout(() => setCooldown((c) => c - 1), 1000);
    return () => clearTimeout(t);
  }, [cooldown]);

  const requestCode = async () => {
    setError(null);
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim())) {
      setError("Enter a valid email address.");
      return;
    }
    setPending(true);
    try {
      await sessions.requestEmailCode({ email: email.trim() });
      setStep("code");
      setCode("");
      setCooldown(RESEND_SECONDS);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setPending(false);
    }
  };

  const verify = async (value: string) => {
    if (value.length !== 6) {
      setError("Enter the 6-digit code from the email.");
      return;
    }
    setError(null);
    setPending(true);
    try {
      const me = await sessions.signInWithEmailCode({ proof: { email: email.trim(), code: value } });
      session.setUser(me);
    } catch (err) {
      setError(errorStatus(err) === 422 ? "That code is wrong or has expired. Check the email, or send a new code." : errorMessage(err));
      setCode("");
      setPending(false);
    }
  };

  if (step === "email") {
    return (
      <form
        className="auth-form"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          void requestCode();
        }}
      >
        {error ? <Alert variant="destructive">{error}</Alert> : null}
        <Field label="Email" hint="We'll email you a 6-digit code and a sign-in link. No account yet? This creates one.">
          <Input type="email" autoComplete="email" value={email} onChange={(e) => setEmail(e.currentTarget.value)} required />
        </Field>
        <Button type="submit" block loading={pending}>
          Email me a code
        </Button>
      </form>
    );
  }

  return (
    <form
      className="auth-form"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void verify(code);
      }}
    >
      <Alert variant="info" icon={<MailIcon />} title="Check your email">
        We sent a code to <strong>{email.trim()}</strong>. It expires in 15 minutes.
      </Alert>
      {error ? <Alert variant="destructive">{error}</Alert> : null}
      <Field label="Verification code">
        <CodeInput value={code} onChange={setCode} onComplete={(v) => void verify(v)} autoFocus disabled={pending} invalid={Boolean(error)} />
      </Field>
      <Button type="submit" block loading={pending}>
        Verify and sign in
      </Button>
      <div className="row" style={{ justifyContent: "space-between" }}>
        <Button
          variant="link"
          size="sm"
          onClick={() => {
            setStep("email");
            setError(null);
          }}
        >
          <ArrowLeftIcon />
          Use a different email
        </Button>
        <Button variant="link" size="sm" disabled={cooldown > 0 || pending} onClick={() => void requestCode()}>
          {cooldown > 0 ? `Resend in ${cooldown}s` : "Resend code"}
        </Button>
      </div>
    </form>
  );
}

/** /sign-in/verify?token=: the link from the sign-in email. */
function VerifyLinkPage() {
  const session = useSession();
  const token = useSearchParams().get("token");
  const [state, setState] = useState<"pending" | "error">("pending");
  const [error, setError] = useState<string>("");

  useEffect(() => {
    if (!token) {
      setState("error");
      setError("This link is missing its token. Open the link from the email again, or request a new one.");
      return;
    }
    let cancelled = false;
    runOnce(`sign-in:${token}`, () => sessions.signInWithEmailCode({ proof: { token } })).then(
      (me) => {
        if (cancelled) return;
        session.setUser(me);
        navigate("/", { replace: true });
      },
      (err) => {
        if (cancelled) return;
        setState("error");
        setError(errorStatus(err) === 422 ? "This sign-in link has expired or was already used. Links work once, for 15 minutes." : errorMessage(err));
      },
    );
    return () => {
      cancelled = true;
    };
  }, [token, session.setUser]);

  if (state === "pending") {
    return (
      <AuthCard title="Signing you in…" description="This only takes a moment.">
        <div style={{ display: "grid", placeItems: "center", padding: "var(--space-4)" }}>
          <Spinner size="lg" />
        </div>
      </AuthCard>
    );
  }
  return (
    <AuthCard title="This link didn't work" description={error} icon={<AlertCircleIcon />} tone="destructive">
      <Link to="/sign-in?method=code" {...buttonProps({ block: true })}>
        Get a new code
      </Link>
    </AuthCard>
  );
}

export const signIn = defineFeature({
  id: "sign-in",
  layout: "auth",
  auth: "guest",
  routes: [
    { path: "/sign-in", component: SignInPage, title: "Sign in" },
    { path: "/sign-in/verify", component: VerifyLinkPage, auth: "any", title: "Signing in" },
  ],
});
