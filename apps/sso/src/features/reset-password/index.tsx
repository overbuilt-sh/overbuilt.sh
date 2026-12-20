import { Link, defineFeature, errorMessage, errorStatus, useSearchParams, useSession } from "@overbuilt/runtime";
import { Alert, AlertCircleIcon, Button, CheckCircleIcon, Field, Input, KeyIcon, MailIcon, PasswordInput, buttonProps } from "@overbuilt/ui";
import { useState, type FormEvent } from "react";
import { accounts } from "../../api";
import { AuthCard } from "../../components/page";

/*
 * /reset-password asks for the email; /reset-password?token= (the emailed
 * link) sets the new password, which also signs out every session.
 */

function ResetPasswordPage() {
  const token = useSearchParams().get("token");
  return token ? <ChoosePassword token={token} /> : <RequestReset />;
}

function RequestReset() {
  const query = useSearchParams();
  const session = useSession();
  const [email, setEmail] = useState(query.get("email") ?? session.user?.email ?? "");
  const [sentTo, setSentTo] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);

  const onSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim())) {
      setError("Enter a valid email address.");
      return;
    }
    setError(null);
    setPending(true);
    try {
      await accounts.requestPasswordReset({ email: email.trim() });
      setSentTo(email.trim());
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setPending(false);
    }
  };

  if (sentTo) {
    return (
      <AuthCard
        title="Check your email"
        description={
          <>
            If there's an account for <strong>{sentTo}</strong>, we sent a link to reset its password. The link works for an hour.
          </>
        }
        icon={<MailIcon />}
        footer={
          <p className="auth-alt">
            <Link to="/sign-in">Back to sign in</Link>
          </p>
        }
      >
        <Button variant="outline" block onClick={() => setSentTo(null)}>
          Use a different email
        </Button>
      </AuthCard>
    );
  }

  return (
    <AuthCard
      title="Reset your password"
      description="Enter your account's email and we'll send you a link to choose a new password."
      icon={<KeyIcon />}
      footer={
        <p className="auth-alt">
          Remembered it? <Link to="/sign-in">Sign in</Link>
        </p>
      }
    >
      <form className="auth-form" onSubmit={onSubmit} noValidate>
        <Field label="Email" error={error ?? undefined}>
          <Input type="email" autoComplete="email" value={email} onChange={(e) => setEmail(e.currentTarget.value)} autoFocus />
        </Field>
        <Button type="submit" block loading={pending}>
          Send reset link
        </Button>
      </form>
    </AuthCard>
  );
}

function ChoosePassword({ token }: { token: string }) {
  const session = useSession();
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [errors, setErrors] = useState<{ password?: string; confirm?: string }>({});
  const [failure, setFailure] = useState<string | null>(null);
  const [expired, setExpired] = useState(false);
  const [done, setDone] = useState(false);
  const [pending, setPending] = useState(false);

  const onSubmit = async (e: FormEvent) => {
    e.preventDefault();
    const found: typeof errors = {};
    if (password.length < 10) found.password = "Use at least 10 characters.";
    else if (password.length > 128) found.password = "Use at most 128 characters.";
    if (confirm !== password) found.confirm = "The passwords don't match.";
    setErrors(found);
    setFailure(null);
    if (Object.keys(found).length > 0) return;
    setPending(true);
    try {
      await accounts.resetPassword({ token, password });
      setDone(true);
      // Every session was signed out, possibly including this one.
      void session.refresh();
    } catch (err) {
      if (errorStatus(err) === 422) setExpired(true);
      else setFailure(errorMessage(err));
    } finally {
      setPending(false);
    }
  };

  if (done) {
    return (
      <AuthCard
        title="Password updated"
        description="For your security, we signed you out on every device. Sign in with your new password."
        icon={<CheckCircleIcon />}
        tone="success"
      >
        <Link to="/sign-in" {...buttonProps({ block: true })}>
          Sign in
        </Link>
      </AuthCard>
    );
  }

  if (expired) {
    return (
      <AuthCard
        title="This link has expired"
        description="Reset links work once, for an hour. Request a new one to continue."
        icon={<AlertCircleIcon />}
        tone="destructive"
      >
        <Link to="/reset-password" {...buttonProps({ block: true })}>
          Request a new link
        </Link>
      </AuthCard>
    );
  }

  return (
    <AuthCard title="Choose a new password" description="This signs you out on every device." icon={<KeyIcon />}>
      <form className="auth-form" onSubmit={onSubmit} noValidate>
        {failure ? <Alert variant="destructive">{failure}</Alert> : null}
        <Field label="New password" hint={errors.password ? undefined : "At least 10 characters."} error={errors.password}>
          <PasswordInput autoComplete="new-password" value={password} onChange={(e) => setPassword(e.currentTarget.value)} autoFocus maxLength={128} />
        </Field>
        <Field label="Confirm password" error={errors.confirm}>
          <PasswordInput autoComplete="new-password" value={confirm} onChange={(e) => setConfirm(e.currentTarget.value)} maxLength={128} />
        </Field>
        <Button type="submit" block loading={pending}>
          Update password
        </Button>
      </form>
    </AuthCard>
  );
}

export const resetPassword = defineFeature({
  id: "reset-password",
  layout: "auth",
  auth: "any",
  routes: [{ path: "/reset-password", component: ResetPasswordPage, title: "Reset password" }],
});
