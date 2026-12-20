import { Link, defineFeature, errorMessage, errorStatus, useMutation, useSearchParams, useSession } from "@overbuilt/runtime";
import { Alert, AlertCircleIcon, Button, CheckCircleIcon, MailIcon, Spinner, buttonProps, toast } from "@overbuilt/ui";
import { useEffect, useState } from "react";
import { accounts } from "../../api";
import { AuthCard, runOnce } from "../../components/page";

/*
 * Email verification: the /verify-email?token= landing page from the email,
 * which needs no session so the link works on any device, and a banner in the
 * app shell while the signed-in address is unverified.
 */

function VerifyEmailPage() {
  const session = useSession();
  const token = useSearchParams().get("token");
  const [state, setState] = useState<{ status: "pending" | "done" | "error"; message?: string; email?: string }>({ status: "pending" });

  useEffect(() => {
    if (!token) {
      setState({ status: "error", message: "This link is missing its token. Open the link from the email again." });
      return;
    }
    let cancelled = false;
    runOnce(`verify:${token}`, () => accounts.verifyEmail({ token })).then(
      (me) => {
        if (cancelled) return;
        if (session.user && session.user.id === me.id) session.setUser(me);
        setState({ status: "done", ...(me.email ? { email: me.email } : {}) });
      },
      (err) => {
        if (cancelled) return;
        setState({
          status: "error",
          message: errorStatus(err) === 422 ? "This verification link has expired or was already used." : errorMessage(err),
        });
      },
    );
    return () => {
      cancelled = true;
    };
    // session.user is read once the request settles; re-running on every session change would re-verify.
  }, [token]);

  if (state.status === "pending") {
    return (
      <AuthCard title="Verifying your email…">
        <div style={{ display: "grid", placeItems: "center", padding: "var(--space-4)" }}>
          <Spinner size="lg" />
        </div>
      </AuthCard>
    );
  }

  if (state.status === "done") {
    return (
      <AuthCard
        title="Email verified"
        description={state.email ? <>Thanks for confirming <strong>{state.email}</strong>.</> : "Thanks for confirming your address."}
        icon={<CheckCircleIcon />}
        tone="success"
      >
        <Link to={session.user ? "/" : "/sign-in"} {...buttonProps({ block: true })}>
          {session.user ? "Continue" : "Sign in"}
        </Link>
      </AuthCard>
    );
  }

  return (
    <AuthCard title="We couldn't verify your email" description={state.message} icon={<AlertCircleIcon />} tone="destructive">
      <div className="stack">
        {session.user && !session.user.emailVerified ? <ResendButton block /> : null}
        <Link to="/" {...buttonProps({ variant: session.user && !session.user.emailVerified ? "outline" : "default", block: true })}>
          {session.user ? "Go to your account" : "Sign in"}
        </Link>
      </div>
    </AuthCard>
  );
}

function ResendButton({ block, size }: { block?: boolean; size?: "sm" }) {
  const resend = useMutation(() => accounts.resendVerification({}), {
    onSuccess: () => toast.success("Verification email sent", "Check your inbox for the link."),
    onError: (err) => toast.error("Couldn't send the email", errorMessage(err)),
  });
  return (
    <Button variant="outline" size={size} block={block} loading={resend.isPending} onClick={() => resend.mutate()}>
      Resend email
    </Button>
  );
}

function VerifyBanner() {
  const { user } = useSession();
  if (!user || user.emailVerified) return null;
  return (
    <Alert variant="warning" icon={<MailIcon />} title="Verify your email address" action={<ResendButton size="sm" />}>
      We sent a link to <strong>{user.email}</strong>. Verifying lets you reset your password and receive account alerts.
    </Alert>
  );
}

export const verifyEmail = defineFeature({
  id: "verify-email",
  layout: "auth",
  auth: "any",
  routes: [{ path: "/verify-email", component: VerifyEmailPage, title: "Verify email" }],
  slots: { banner: VerifyBanner },
});
