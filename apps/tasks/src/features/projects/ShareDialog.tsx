import { errorMessage, formatRelative, navigate, useQueryClient, useUser } from "@overbuilt/runtime";
import { Avatar, Button, ConfirmDialog, Dialog, Field, Input, MailIcon, Skeleton, XIcon, toast } from "@overbuilt/ui";
import { useState, type FormEvent } from "react";
import { projectsApi } from "../../api";
import { LoadError } from "../../components/atoms";
import type { Member, Project } from "../../lib/model";
import { TASKS_KEY, useProject, useTasksMutation } from "../../lib/queries";

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

/** Members of a project, invitations by email, and removing or leaving. */
export function ShareDialog({ open, onOpenChange, project }: { open: boolean; onOpenChange: (open: boolean) => void; project: Project }) {
  const me = useUser();
  const detail = useProject(open ? project.id : undefined);
  const owner = project.role === "owner";
  const [email, setEmail] = useState("");
  const [error, setError] = useState<string | undefined>();
  const [removing, setRemoving] = useState<Member | null>(null);
  const queryClient = useQueryClient();

  const invite = useTasksMutation((address: string) => projectsApi.invite({ id: project.id, email: address }), {
    onSuccess: (_, address) => {
      setEmail("");
      toast.success("Invitation sent", `We emailed ${address}.`);
    },
    onError: (e) => setError(errorMessage(e)),
  });
  const cancel = useTasksMutation((invitationId: string) => projectsApi.cancelInvitation({ id: project.id, invitationId }), {
    errorTitle: "Couldn't cancel the invitation",
  });

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const address = email.trim();
    if (!EMAIL.test(address)) return setError("Enter an email address, like sam@example.com.");
    if (address.toLowerCase() === (me.email ?? "").toLowerCase()) return setError("That's you. You're already in this project.");
    if (detail.data?.members.some((m) => m.person.email.toLowerCase() === address.toLowerCase())) return setError("They're already a member.");
    setError(undefined);
    invite.mutate(address);
  };

  const remove = async (member: Member) => {
    const self = member.person.id === me.id;
    try {
      await projectsApi.removeMember({ id: project.id, userId: member.person.id });
    } catch (e) {
      toast.error(self ? "Couldn't leave the project" : "Couldn't remove them", errorMessage(e));
      throw e;
    }
    if (self) {
      onOpenChange(false);
      navigate("/", { replace: true });
      toast(`You left ${project.name}`);
    } else {
      toast.success(`Removed ${member.person.name}`);
    }
    void queryClient.invalidate(TASKS_KEY);
  };

  const members = detail.data?.members ?? [];
  const invitations = detail.data?.invitations ?? [];

  return (
    <Dialog open={open} onOpenChange={onOpenChange} title={`Share “${project.name}”`} description="Members see every task in the project and can add, edit and comment." size="lg">
      <div className="share">
        {owner ? (
          <form onSubmit={submit} noValidate className="share-invite">
            <Field label="Invite by email" error={error} hint={error ? undefined : "They'll get an email, and see the invitation when they sign in with that address."}>
              <div className="share-invite-row">
                <Input type="email" value={email} onChange={(e) => setEmail(e.currentTarget.value)} placeholder="name@example.com" autoComplete="off" maxLength={254} />
                <Button type="submit" loading={invite.isPending}>
                  <MailIcon />
                  Invite
                </Button>
              </div>
            </Field>
          </form>
        ) : (
          <p className="tk-quiet">Only the project's owner can invite people.</p>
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
                      <span className="share-role">{m.role === "owner" ? "Owner" : "Member"}</span>
                      {self && m.role !== "owner" ? (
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
                      <span className="share-pending-icon">
                        <MailIcon />
                      </span>
                      <div className="share-who">
                        <strong>{inv.email}</strong>
                        <span>Invited {formatRelative(inv.createdAt)}</span>
                      </div>
                      <Button variant="ghost" size="sm" onClick={() => cancel.mutate(inv.id)} aria-label={`Cancel the invitation to ${inv.email}`}>
                        <XIcon />
                        Cancel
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
        title={removing?.person.id === me.id ? `Leave “${project.name}”?` : `Remove ${removing?.person.name}?`}
        description={
          removing?.person.id === me.id
            ? "You'll lose access to its tasks. The owner can invite you again."
            : "They'll lose access to the project and its tasks. You can invite them again later."
        }
        confirmLabel={removing?.person.id === me.id ? "Leave project" : "Remove"}
        onConfirm={() => (removing ? remove(removing) : undefined)}
      />
    </Dialog>
  );
}
