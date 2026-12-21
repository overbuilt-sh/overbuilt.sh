import { defineFeature, errorMessage, formatDate, useMutation, useSession, useUser } from "@overbuilt/runtime";
import {
  Avatar,
  Badge,
  Button,
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
  CheckCircleIcon,
  CopyField,
  Field,
  Input,
  UserIcon,
  toast,
} from "@overbuilt/ui";
import { useState, type FormEvent } from "react";
import { accounts } from "../../api";
import { PageBody, PageHeader } from "../../components/page";
import "./profile.css";

function ProfilePage() {
  const user = useUser();
  return (
    <>
      <PageHeader title="Profile" description="How you appear across Overbuilt apps, and how you sign in." />
      <PageBody width="narrow" settings>
      <div className="profile-summary">
        <Avatar name={user.displayName || user.email || "?"} size="xl" />
        <div style={{ minWidth: 0 }}>
          <p style={{ fontWeight: 600, fontSize: "var(--text-lg)" }}>{user.displayName}</p>
          <p className="muted" style={{ overflowWrap: "anywhere" }}>
            {user.email}
          </p>
          {user.createdAt ? <p className="muted" style={{ fontSize: "var(--text-xs)", marginTop: 2 }}>Member since {formatDate(user.createdAt)}</p> : null}
        </div>
      </div>
      <DisplayNameCard />
      <EmailCard />
      <PasswordCard />
      <Card>
        <CardHeader>
          <CardTitle as="h2">Account ID</CardTitle>
          <CardDescription>Support or the API may ask for this.</CardDescription>
        </CardHeader>
        <CardContent>
          <CopyField value={user.id ?? ""} aria-label="Account ID" />
        </CardContent>
      </Card>
      </PageBody>
    </>
  );
}

function DisplayNameCard() {
  const user = useUser();
  const session = useSession();
  const [name, setName] = useState(user.displayName ?? "");
  const [error, setError] = useState<string | undefined>();
  const save = useMutation((displayName: string) => accounts.updateProfile({ displayName }), {
    onSuccess: (me) => {
      session.setUser(me);
      toast.success("Name updated");
    },
    onError: (err) => setError(errorMessage(err)),
  });
  const trimmed = name.trim();
  const changed = trimmed !== (user.displayName ?? "");

  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    if (!trimmed) return setError("Your name can't be empty.");
    if (trimmed.length > 80) return setError("Use at most 80 characters.");
    setError(undefined);
    save.mutate(trimmed);
  };

  return (
    <Card>
      <form onSubmit={onSubmit} noValidate>
        <CardHeader>
          <CardTitle as="h2">Display name</CardTitle>
          <CardDescription>Shown to people you share projects with.</CardDescription>
        </CardHeader>
        <CardContent>
          <Field label="Name" error={error}>
            <Input value={name} onChange={(e) => setName(e.currentTarget.value)} maxLength={80} autoComplete="name" style={{ maxWidth: "24rem" }} />
          </Field>
        </CardContent>
        <CardFooter align="between">
          <span className="muted" style={{ fontSize: "var(--text-xs)" }}>
            Up to 80 characters.
          </span>
          <Button type="submit" size="sm" disabled={!changed} loading={save.isPending}>
            Save
          </Button>
        </CardFooter>
      </form>
    </Card>
  );
}

function EmailCard() {
  const user = useUser();
  const resend = useMutation(() => accounts.resendVerification({}), {
    onSuccess: () => toast.success("Verification email sent", `Check ${user.email} for the link.`),
    onError: (err) => toast.error("Couldn't send the email", errorMessage(err)),
  });
  return (
    <Card>
      <CardHeader actions={user.emailVerified ? <Badge variant="success"><CheckCircleIcon />Verified</Badge> : <Badge variant="warning">Unverified</Badge>}>
        <CardTitle as="h2">Email</CardTitle>
        <CardDescription>Where we send sign-in codes and account alerts.</CardDescription>
      </CardHeader>
      <CardContent>
        <Field label="Email address">
          <Input value={user.email ?? ""} readOnly style={{ maxWidth: "24rem" }} />
        </Field>
      </CardContent>
      {user.emailVerified ? null : (
        <CardFooter align="between">
          <span className="muted" style={{ fontSize: "var(--text-xs)" }}>
            Didn't get the verification email?
          </span>
          <Button size="sm" variant="outline" loading={resend.isPending} onClick={() => resend.mutate()}>
            Resend
          </Button>
        </CardFooter>
      )}
    </Card>
  );
}

function PasswordCard() {
  const user = useUser();
  const send = useMutation(() => accounts.requestPasswordReset({ email: user.email ?? "" }), {
    onSuccess: () => toast.success("Check your email", `We sent a link to ${user.email}. It works for an hour.`),
    onError: (err) => toast.error("Couldn't send the email", errorMessage(err)),
  });
  return (
    <Card>
      <CardHeader actions={user.hasPassword ? <Badge variant="outline">Set</Badge> : <Badge variant="outline"><UserIcon />Code only</Badge>}>
        <CardTitle as="h2">Password</CardTitle>
        <CardDescription>
          {user.hasPassword
            ? "To change your password, we'll email you a link. Changing it signs you out everywhere."
            : "You sign in with emailed codes. Add a password to sign in without checking your email."}
        </CardDescription>
      </CardHeader>
      <div style={{ height: "var(--space-6)" }} />
      <CardFooter>
        <Button size="sm" variant="outline" loading={send.isPending} onClick={() => send.mutate()}>
          {user.hasPassword ? "Email me a reset link" : "Email me a link to set one"}
        </Button>
      </CardFooter>
    </Card>
  );
}

export const profile = defineFeature({
  id: "profile",
  routes: [{ path: "/profile", component: ProfilePage }],
  nav: { label: "Profile", icon: UserIcon, section: "Account", order: 10 },
});
