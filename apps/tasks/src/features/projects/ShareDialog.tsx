import { errorMessage, formatRelative, navigate, useQueryClient, useUser } from "@overbuilt/runtime";
import { Avatar, Button, ConfirmDialog, Dialog, Field, Input, MailIcon, Skeleton, XIcon, toast } from "@overbuilt/ui";
import { useState, type FormEvent } from "react";
import { projectsApi, workspacesApi } from "../../api";
import { LoadError } from "../../components/atoms";
import type { Invitation, Member, Project, Workspace } from "../../lib/model";
import { TASKS_KEY, useProject, useTasksMutation, useWorkspace } from "../../lib/queries";

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

/** Members of a project, invitations by email, and removing or leaving. */
export function ShareDialog({ open, onOpenChange, project }: { open: boolean; onOpenChange: (open: boolean) => void; project: Project }) {
  const detail = useProject(open ? project.id : undefined);
  return (
    <ShareDialogView
      open={open}
      onOpenChange={onOpenChange}
      kind="project"
      name={project.name}
      owner={project.role === "owner"}
      description="Members see every task in the project and can add, edit and comment."
      detail={detail}
      invite={(email) => projectsApi.invite({ id: project.id, email })}
      resend={(invitationId) => projectsApi.resendInvitation({ id: project.id, invitationId })}
      cancel={(invitationId) => projectsApi.cancelInvitation({ id: project.id, invitationId })}
      remove={(userId) => projectsApi.removeMember({ id: project.id, userId })}
    />
  );
}

/** Members of a workspace: they can see and work in every project inside it. */
export function WorkspaceShareDialog({ open, onOpenChange, workspace }: { open: boolean; onOpenChange: (open: boolean) => void; workspace: Workspace }) {
  const detail = useWorkspace(open ? workspace.id : undefined);
  return (
    <ShareDialogView
      open={open}
      onOpenChange={onOpenChange}
      kind="workspace"
      name={workspace.name}
      owner={workspace.role === "owner"}
      description="Members see every project in the workspace, including ones added later, and can work in them."
      detail={detail}
      invite={(email) => workspacesApi.inviteToWorkspace({ id: workspace.id, email })}
      resend={(invitationId) => workspacesApi.resendWorkspaceInvitation({ id: workspace.id, invitationId })}
      cancel={(invitationId) => workspacesApi.cancelWorkspaceInvitation({ id: workspace.id, invitationId })}
      remove={(userId) => workspacesApi.removeWorkspaceMember({ id: workspace.id, userId })}
    />
  );
}

interface ShareDetail {
  isLoading: boolean;
  isError: boolean;
  error: unknown;
  data?: { members: Member[]; invitations: Invitation[] } | undefined;
  refetch: () => unknown;
}

/** An invitation that was just emailed, or that couldn't be. */
interface Sent {
  email?: string;
  emailFailed?: boolean;
}

function ShareDialogView({
  open,
  onOpenChange,
  kind,
  name,
  owner,
  description,
  detail,
  invite,
  resend,
  cancel,
  remove,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  kind: "project" | "workspace";
  name: string;
  owner: boolean;
  description: string;
  detail: ShareDetail;
  invite: (email: string) => Promise<Sent>;
  resend: (invitationId: string) => Promise<Sent>;
  cancel: (invitationId: string) => Promise<unknown>;
  remove: (userId: string) => Promise<unknown>;
}) {
  const me = useUser();
  const [email, setEmail] = useState("");
  const [error, setError] = useState<string | undefined>();
  const [resending, setResending] = useState<string | null>(null);
  const [removing, setRemoving] = useState<Member | null>(null);
  const queryClient = useQueryClient();

  const inviteMutation = useTasksMutation((address: string) => invite(address), {
    onSuccess: (sent, address) => {
      setEmail("");
      report(sent, address);
    },
    onError: (e) => setError(errorMessage(e)),
  });
  const resendMutation = useTasksMutation((invitation: Invitation) => resend(invitation.id), {
    onSuccess: (sent, invitation) => report(sent, invitation.email),
    errorTitle: "Couldn't send it again",
  });
  const cancelMutation = useTasksMutation((invitationId: string) => cancel(invitationId), { errorTitle: "Couldn't cancel the invitation" });

  const report = (sent: Sent, address: string) => {
    if (sent.emailFailed) toast.error("The email didn't go out", `${address} is still invited. Check the address, or tell them to sign in with it.`);
    else toast.success("Invitation sent", `We emailed ${address}.`);
  };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const address = email.trim();
    if (!EMAIL.test(address)) return setError("Enter an email address, like sam@example.com.");
    if (address.toLowerCase() === (me.email ?? "").toLowerCase()) return setError(`That's you. You're already in this ${kind}.`);
    if (detail.data?.members.some((m) => m.person.email.toLowerCase() === address.toLowerCase())) return setError("They're already a member.");
    setError(undefined);
    inviteMutation.mutate(address);
  };

  const removeMember = async (member: Member) => {
    const self = member.person.id === me.id;
    try {
      await remove(member.person.id);
    } catch (e) {
      toast.error(self ? `Couldn't leave the ${kind}` : "Couldn't remove them", errorMessage(e));
      throw e;
    }
    if (self) {
      onOpenChange(false);
      navigate("/", { replace: true });
      toast(`You left ${name}`);
    } else {
      toast.success(`Removed ${member.person.name}`);
    }
    void queryClient.invalidate(TASKS_KEY);
  };

  const members = detail.data?.members ?? [];
  const invitations = detail.data?.invitations ?? [];
  const leaving = removing?.person.id === me.id;

  return (
    <Dialog open={open} onOpenChange={onOpenChange} title={`Share “${name}”`} description={description} size="lg">
      <div className="share">
        {owner ? (
          <form onSubmit={submit} noValidate className="share-invite">
            <Field label="Invite by email" error={error} hint={error ? undefined : "They'll get an email, and see the invitation when they sign in with that address."}>
              <div className="share-invite-row">
                <Input type="email" value={email} onChange={(e) => setEmail(e.currentTarget.value)} placeholder="name@example.com" autoComplete="off" maxLength={254} />
                <Button type="submit" loading={inviteMutation.isPending}>
                  <MailIcon />
                  Invite
                </Button>
              </div>
            </Field>
          </form>
        ) : (
          <p className="tk-quiet">Only the {kind}'s owner can invite people.</p>
        )}

        {detail.isLoading ? (
          <div className="share-list">
            <Skeleton height="2.75rem" />
            <Skeleton height="2.75rem" />
          </div>
        ) : detail.isError ? (
          <LoadError error={detail.error} retry={() => void detail.refetch()} what="members" />
        ) : (
          <>
            <section aria-labelledby="share-members">
              <h3 id="share-members" className="share-heading">
                Members <span className="tk-section-count">{members.length}</span>
              </h3>
              <ul className="share-list">
                {members.map((m) => {
                  const self = m.person.id === me.id;
                  return (
                    <li key={m.person.id} className="share-row">
                      <Avatar name={m.person.name} />
                      <div className="share-who">
                        <strong>
                          {m.person.name}
                          {self ? <span className="tk-quiet"> (you)</span> : null}
                        </strong>
                        <span>{m.person.email}</span>
                      </div>
                      <span className="share-role">{m.role === "owner" ? "Owner" : m.viaWorkspace ? "Via workspace" : "Member"}</span>
                      {m.viaWorkspace ? (
                        // They're here through the workspace; manage them there.
                        <span className="share-action-space" aria-hidden="true" />
                      ) : self && m.role !== "owner" ? (
                        <Button variant="outline" size="sm" onClick={() => setRemoving(m)}>
                          Leave
                        </Button>
                      ) : owner && !self ? (
                        <Button variant="ghost" size="icon-sm" onClick={() => setRemoving(m)} aria-label={`Remove ${m.person.name}`} title="Remove">
                          <XIcon />
                        </Button>
                      ) : (
                        <span className="share-action-space" aria-hidden="true" />
                      )}
                    </li>
                  );
                })}
              </ul>
            </section>
            {owner && invitations.length > 0 ? (
              <section aria-labelledby="share-pending">
                <h3 id="share-pending" className="share-heading">
                  Pending invitations <span className="tk-section-count">{invitations.length}</span>
                </h3>
                <ul className="share-list">
                  {invitations.map((inv) => (
                    <li key={inv.id} className="share-row">
                      <span className="share-pending-icon" data-failed={inv.emailFailed || undefined}>
                        <MailIcon />
                      </span>
                      <div className="share-who">
                        <strong>{inv.email}</strong>
                        {inv.emailFailed ? (
                          <span className="share-failed">The email didn't go out. Check the address.</span>
                        ) : (
                          <span>
                            Invited {formatRelative(inv.createdAt)}
                            {inv.emailedAt !== inv.createdAt ? ` · emailed again ${formatRelative(inv.emailedAt)}` : ""}
                          </span>
                        )}
                      </div>
                      <Button
                        variant={inv.emailFailed ? "outline" : "ghost"}
                        size="sm"
                        onClick={() => {
                          setResending(inv.id);
                          void resendMutation.mutateAsync(inv).catch(() => undefined).finally(() => setResending(null));
                        }}
                        disabled={resending !== null}
                        loading={resending === inv.id}
                        aria-label={`Resend the invitation to ${inv.email}`}
                      >
                        Resend
                      </Button>
                      <Button variant="ghost" onClick={() => cancelMutation.mutate(inv.id)} size="icon-sm" title="Cancel" aria-label={`Cancel the invitation to ${inv.email}`}>
                        <XIcon />
                      </Button>
                    </li>
                  ))}
                </ul>
              </section>
            ) : null}
          </>
        )}
      </div>
      <ConfirmDialog
        open={removing !== null}
        onOpenChange={(o) => !o && setRemoving(null)}
        title={leaving ? `Leave “${name}”?` : `Remove ${removing?.person.name}?`}
        description={
          kind === "workspace"
            ? leaving
              ? "You'll lose access to its projects, unless one was shared with you directly. The owner can invite you again."
              : "They'll lose access to its projects, unless one was shared with them directly. You can invite them again later."
            : leaving
              ? "You'll lose access to its tasks. The owner can invite you again."
              : "They'll lose access to the project and its tasks. You can invite them again later."
        }
        confirmLabel={leaving ? `Leave ${kind}` : "Remove"}
        onConfirm={() => (removing ? removeMember(removing) : undefined)}
      />
    </Dialog>
  );
}
