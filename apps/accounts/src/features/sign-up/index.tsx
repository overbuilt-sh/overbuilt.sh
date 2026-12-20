import { Link, defineFeature, errorMessage, errorStatus, useSearchParams, useSession } from "@overbuilt/runtime";
import { Alert, Button, Field, Input, PasswordInput, toast } from "@overbuilt/ui";
import { useState, type FormEvent } from "react";
import { accounts } from "../../api";
import { AuthCard } from "../../components/page";

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

interface Errors {
  displayName?: string;
  email?: string;
  password?: string;
}

function validate(displayName: string, email: string, password: string): Errors {
  const errors: Errors = {};
  if (!displayName.trim()) errors.displayName = "Tell us what to call you.";
  else if (displayName.trim().length > 80) errors.displayName = "Use at most 80 characters.";
  if (!EMAIL.test(email.trim())) errors.email = "Enter a valid email address.";
  if (password.length < 10) errors.password = "Use at least 10 characters.";
  else if (password.length > 128) errors.password = "Use at most 128 characters.";
  return errors;
}

function SignUpPage() {
  const session = useSession();
  const returnTo = useSearchParams().get("return_to");
  const [displayName, setDisplayName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [errors, setErrors] = useState<Errors>({});
  const [formError, setFormError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const signInPath = returnTo ? `/sign-in?return_to=${encodeURIComponent(returnTo)}` : "/sign-in";

  const onSubmit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const form = e.currentTarget;
    const found = validate(displayName, email, password);
    setErrors(found);
    setFormError(null);
    if (Object.keys(found).length > 0) {
      requestAnimationFrame(() => form.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus());
      return;
    }
    setPending(true);
    try {
      const me = await accounts.signUp({ account: { displayName: displayName.trim(), email: email.trim(), password } });
      toast.success("Welcome to Overbuilt", "We sent a link to verify your email address.");
      session.setUser(me);
    } catch (err) {
      if (errorStatus(err) === 409) setErrors({ email: "An account with this email already exists." });
      else setFormError(errorMessage(err));
      setPending(false);
    }
  };

  return (
    <AuthCard
      title="Create your account"
      description="One account for Tasks and every Overbuilt app."
      footer={
        <p className="auth-alt">
          Already have an account? <Link to={signInPath}>Sign in</Link>
        </p>
      }
    >
      <form className="auth-form" onSubmit={onSubmit} noValidate>
        {formError ? <Alert variant="destructive">{formError}</Alert> : null}
        <Field label="Name" error={errors.displayName}>
          <Input autoComplete="name" value={displayName} onChange={(e) => {
              setDisplayName(e.currentTarget.value);
              setErrors(({ displayName: _, ...rest }) => rest);
            }} maxLength={80} autoFocus />
        </Field>
        <Field
          label="Email"
          error={
            errors.email ? (
              errors.email.startsWith("An account") ? (
                <>
                  {errors.email} <Link to={`/sign-in?email=${encodeURIComponent(email.trim())}`} className="text-link">Sign in instead</Link>
                </>
              ) : (
                errors.email
              )
            ) : undefined
          }
        >
          <Input
            type="email"
            autoComplete="email"
            value={email}
            onChange={(e) => {
              setEmail(e.currentTarget.value);
              setErrors(({ email: _, ...rest }) => rest);
            }}
          />
        </Field>
        <Field label="Password" hint={errors.password ? undefined : "At least 10 characters. A short sentence works well."} error={errors.password}>
          <PasswordInput autoComplete="new-password" value={password} onChange={(e) => {
              setPassword(e.currentTarget.value);
              setErrors(({ password: _, ...rest }) => rest);
            }}
            maxLength={128}
          />
        </Field>
        <Button type="submit" block loading={pending}>
          Create account
        </Button>
        <p className="auth-alt" style={{ fontSize: "var(--text-xs)" }}>
          Prefer no password? <Link to="/sign-in?method=code">Sign in with an emailed code</Link> and we'll create your account.
        </p>
      </form>
    </AuthCard>
  );
}

export const signUp = defineFeature({
  id: "sign-up",
  layout: "auth",
  auth: "guest",
  routes: [{ path: "/sign-up", component: SignUpPage, title: "Create account" }],
});
