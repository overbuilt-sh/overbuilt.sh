import { errorMessage, navigate } from "@overbuilt/runtime";
import { Button, CheckIcon, Dialog, Field, Input, Select, Textarea } from "@overbuilt/ui";
import { useEffect, useState, type CSSProperties, type FormEvent } from "react";
import { projectsApi } from "../../api";
import { COLORS, isCustomColor, nextColor, project as toProject, type Project, type ProjectColor } from "../../lib/model";
import { useProjects, useTasksMutation, useWorkspaces } from "../../lib/queries";

/** Creates a project, or edits one's name, description, color and workspace. */
export function ProjectDialog({
  open,
  onOpenChange,
  project,
  workspaceId,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  project?: Project;
  /** For a new project: the workspace to start in. */
  workspaceId?: string | undefined;
}) {
  const editing = Boolean(project);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [color, setColor] = useState<ProjectColor>("blue");
  const [error, setError] = useState<string | undefined>();
  const [formError, setFormError] = useState<string | undefined>();
  const [workspace, setWorkspace] = useState("");
  const projects = useProjects({ includeArchived: true });
  const workspaces = useWorkspaces();

  useEffect(() => {
    if (!open) return;
    setName(project?.name ?? "");
    setDescription(project?.description ?? "");
    setWorkspace(project ? (project.workspaceId ?? "") : (workspaceId ?? ""));
    setColor(project?.color ?? nextColor((projects.data ?? []).filter((p) => !p.isInbox).map((p) => p.color)));
    setError(undefined);
    setFormError(undefined);
    // Only when it opens: a refetch mustn't change a color someone picked.
  }, [open, project, workspaceId]);

  const save = useTasksMutation(
    async () => {
      const fields = { name: name.trim(), description: description.trim(), color };
      // "" moves an existing project to the top level; a new one just leaves it out.
      const res = project
        ? await projectsApi.updateProject({ id: project.id, ...fields, ...(workspace !== (project.workspaceId ?? "") ? { workspaceId: workspace } : {}) })
        : await projectsApi.createProject({ ...fields, ...(workspace ? { workspaceId: workspace } : {}) });
      return toProject(res);
    },
    {
      onSuccess: (saved) => {
        onOpenChange(false);
        if (!editing) navigate(`/projects/${saved.id}`);
      },
      onError: (e) => setFormError(errorMessage(e)),
    },
  );

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return setError("Give the project a name.");
    if (name.trim().length > 80) return setError("Use at most 80 characters.");
    setError(undefined);
    save.mutate();
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !save.isPending && onOpenChange(o)}
      title={editing ? "Edit project" : "New project"}
      description={editing ? undefined : "A list of tasks you can keep to yourself or share with others."}
    >
      <form onSubmit={submit} noValidate className="proj-form" id="project-form">
        <Field label="Name" error={error} required>
          <Input value={name} onChange={(e) => setName(e.currentTarget.value)} maxLength={80} autoFocus />
        </Field>
        <Field label="Description" optional>
          <Textarea value={description} onChange={(e) => setDescription(e.currentTarget.value)} maxLength={2000} rows={3} placeholder="What's this project about?" />
        </Field>
        {(workspaces.data ?? []).length > 0 ? (
          <Field label="Workspace" hint={workspace ? "Everyone in the workspace can see and work in this project." : undefined}>
            <Select value={workspace} onChange={(e) => setWorkspace(e.currentTarget.value)}>
              <option value="">None</option>
              {(workspaces.data ?? []).map((w) => (
                <option key={w.id} value={w.id}>
                  {w.name}
                </option>
              ))}
            </Select>
          </Field>
        ) : null}
        <fieldset className="proj-colors">
          <legend className="ob-label">Color</legend>
          <div className="proj-swatches">
            {COLORS.map((c) => (
              <label key={c} className="proj-swatch" data-color={c} title={c}>
                <input type="radio" name="color" value={c} checked={color === c} onChange={() => setColor(c)} aria-label={c} />
                <CheckIcon />
              </label>
            ))}
            {/* Any other color, from the system picker. */}
            <label
              className="proj-swatch proj-swatch-custom"
              data-selected={isCustomColor(color) || undefined}
              style={isCustomColor(color) ? ({ "--c": color } as CSSProperties) : undefined}
              title="Custom color"
            >
              <input
                type="color"
                value={isCustomColor(color) ? color : "#3e8ef7"}
                onChange={(event) => setColor(event.target.value.toLowerCase() as ProjectColor)}
                aria-label="Custom color"
              />
              <CheckIcon />
            </label>
          </div>
        </fieldset>
        {formError ? (
          <p className="tk-form-error" role="alert">
            {formError}
          </p>
        ) : null}
        <div className="proj-form-actions">
          <Button variant="outline" onClick={() => onOpenChange(false)} disabled={save.isPending}>
            Cancel
          </Button>
          <Button type="submit" loading={save.isPending}>
            {editing ? "Save changes" : "Create project"}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
