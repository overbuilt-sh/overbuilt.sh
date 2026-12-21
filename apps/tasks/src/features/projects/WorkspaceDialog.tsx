import { errorMessage } from "@overbuilt/runtime";
import { Button, Dialog, Field, Input } from "@overbuilt/ui";
import { useEffect, useState, type FormEvent } from "react";
import { workspacesApi } from "../../api";
import type { Workspace } from "../../lib/model";
import { useTasksMutation } from "../../lib/queries";

/** Creates a workspace, or renames one. */
export function WorkspaceDialog({ open, onOpenChange, workspace }: { open: boolean; onOpenChange: (open: boolean) => void; workspace?: Workspace }) {
  const editing = Boolean(workspace);
  const [name, setName] = useState("");
  const [error, setError] = useState<string | undefined>();

  useEffect(() => {
    if (!open) return;
    setName(workspace?.name ?? "");
    setError(undefined);
  }, [open, workspace]);

  const save = useTasksMutation(
    () => (workspace ? workspacesApi.updateWorkspace({ id: workspace.id, name: name.trim() }) : workspacesApi.createWorkspace({ name: name.trim() })),
    {
      onSuccess: () => onOpenChange(false),
      onError: (e) => setError(errorMessage(e)),
    },
  );

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return setError("Give the workspace a name.");
    if (name.trim().length > 80) return setError("Use at most 80 characters.");
    setError(undefined);
    save.mutate();
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !save.isPending && onOpenChange(o)}
      title={editing ? "Rename workspace" : "New workspace"}
      description={editing ? undefined : "Group projects in the sidebar. Share the workspace to share every project in it."}
    >
      <form onSubmit={submit} noValidate className="proj-form">
        <Field label="Name" error={error} required>
          <Input value={name} onChange={(e) => setName(e.currentTarget.value)} maxLength={80} autoFocus placeholder="e.g. Acme" />
        </Field>
        <div className="proj-form-actions">
          <Button variant="outline" onClick={() => onOpenChange(false)} disabled={save.isPending}>
            Cancel
          </Button>
          <Button type="submit" loading={save.isPending}>
            {editing ? "Save" : "Create workspace"}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
