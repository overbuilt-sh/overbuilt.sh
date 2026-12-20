import { Button, Checkbox, Field, Input, PasswordInput, PlusIcon, Select, TagInput, Textarea, TrashIcon } from "@overbuilt/ui";
import type { ReactNode } from "react";
import { initialValues, singular, type FieldSpec, type FieldValue, type FormValues } from "./fields";

/*
 * Renders FieldSpecs as controls. Values and errors are plain objects keyed by
 * field name (errors by dotted path), so the caller owns all state.
 */

export interface SchemaFormProps {
  fields: FieldSpec[];
  values: FormValues;
  onChange: (values: FormValues) => void;
  errors?: Record<string, string>;
  disabled?: boolean;
  /** Prefix for error paths of nested forms. */
  path?: string;
}

export function SchemaFields({ fields, values, onChange, errors = {}, disabled, path = "" }: SchemaFormProps) {
  return (
    <div className="ob-schema-fields">
      {fields.map((field) => {
        const fieldPath = path ? `${path}.${field.name}` : field.name;
        return (
          <SchemaField
            key={field.name}
            field={field}
            path={fieldPath}
            value={values[field.name]}
            onChange={(v) => onChange({ ...values, [field.name]: v })}
            errors={errors}
            disabled={disabled}
          />
        );
      })}
    </div>
  );
}

interface SchemaFieldProps {
  field: FieldSpec;
  path: string;
  value: FieldValue | undefined;
  onChange: (value: FieldValue) => void;
  errors: Record<string, string>;
  disabled: boolean | undefined;
}

function hintFor(field: FieldSpec): ReactNode {
  const parts: string[] = [];
  if (field.description) parts.push(field.description);
  if (field.kind === "text" && field.maxLength !== undefined && field.minLength !== undefined && field.minLength > 1) {
    parts.push(`${field.minLength}–${field.maxLength} characters.`);
  } else if (field.kind === "text" && field.minLength !== undefined && field.minLength > 1) {
    parts.push(`At least ${field.minLength} characters.`);
  }
  if (field.kind === "string-list") parts.push("Press Enter after each value.");
  if (field.kind === "text" && field.format === "date-time") parts.push("In your local time.");
  return parts.length ? parts.join(" ") : undefined;
}

export function SchemaField({ field, path, value, onChange, errors, disabled }: SchemaFieldProps) {
  const error = errors[path];
  const common = { label: field.label, hint: hintFor(field), error, required: field.required, optional: !field.required, disabled };
  const id = `sf-${path.replace(/[^a-zA-Z0-9_-]/g, "-")}`;

  switch (field.kind) {
    case "text": {
      const text = typeof value === "string" ? value : "";
      const inputProps = {
        id,
        value: text,
        onChange: (e: { currentTarget: { value: string } }) => onChange(e.currentTarget.value),
        maxLength: field.maxLength,
        name: path,
      };
      let control: ReactNode;
      if (field.multiline) control = <Textarea {...inputProps} rows={4} />;
      else if (field.format === "password") control = <PasswordInput {...inputProps} autoComplete="new-password" />;
      else {
        const type = field.format === "email" ? "email" : field.format === "date-time" ? "datetime-local" : field.format === "date" ? "date" : field.format === "uri" ? "url" : "text";
        control = <Input {...inputProps} type={type} autoComplete={field.format === "email" ? "email" : "off"} spellCheck={type === "text" ? undefined : false} />;
      }
      return (
        <Field {...common} id={id}>
          {control}
        </Field>
      );
    }
    case "number":
      return (
        <Field {...common} id={id}>
          <Input
            type="number"
            inputMode={field.integer ? "numeric" : "decimal"}
            step={field.integer ? 1 : "any"}
            min={field.minimum}
            max={field.maximum}
            value={typeof value === "string" ? value : ""}
            onChange={(e) => onChange(e.currentTarget.value)}
          />
        </Field>
      );
    case "boolean":
      return (
        <div className="ob-field">
          <Checkbox
            label={field.label}
            description={field.description}
            checked={value === true}
            disabled={disabled}
            onChange={(e) => onChange(e.currentTarget.checked)}
          />
          {error ? <p className="ob-field-error">{error}</p> : null}
        </div>
      );
    case "enum":
      return (
        <Field {...common} id={id}>
          <Select
            value={typeof value === "string" ? value : ""}
            onChange={(e) => onChange(e.currentTarget.value)}
            placeholder={field.required ? "Choose…" : undefined}
            options={[...(field.required ? [] : [{ value: "", label: "None" }]), ...field.options.map((o) => ({ value: o, label: o }))]}
          />
        </Field>
      );
    case "string-list": {
      const list = Array.isArray(value) ? (value as string[]) : [];
      return (
        <Field {...common} id={id}>
          <TagInput
            value={list}
            onChange={onChange}
            disabled={disabled}
            {...(field.maxItems !== undefined ? { max: field.maxItems } : {})}
            placeholder={field.item.options ? `One of: ${field.item.options.join(", ")}` : undefined}
          />
        </Field>
      );
    }
    case "object":
      return (
        <fieldset className="ob-schema-group">
          <legend>
            {field.label}
            {field.required ? null : <span className="ob-field-optional"> (optional)</span>}
          </legend>
          {field.description ? <p className="ob-field-hint">{field.description}</p> : null}
          <SchemaFields
            fields={field.fields}
            values={(value as FormValues) ?? {}}
            onChange={onChange}
            errors={errors}
            disabled={disabled}
            path={path}
          />
        </fieldset>
      );
    case "object-list": {
      const rows = Array.isArray(value) ? (value as FormValues[]) : [];
      const itemLabel = singular(field.label);
      const canAdd = field.maxItems === undefined || rows.length < field.maxItems;
      const minRows = field.minItems ?? 0;
      return (
        <fieldset className="ob-schema-group">
          <legend>
            {field.label}
            {field.required ? null : <span className="ob-field-optional"> (optional)</span>}
          </legend>
          {field.description ? <p className="ob-field-hint">{field.description}</p> : null}
          {rows.map((row, i) => (
            <div className="ob-schema-row" key={i}>
              <div className="ob-schema-row-head">
                <span>
                  {itemLabel} {i + 1}
                </span>
                <Button
                  variant="ghost"
                  size="icon-sm"
                  aria-label={`Remove ${itemLabel.toLowerCase()} ${i + 1}`}
                  disabled={disabled || rows.length <= minRows}
                  onClick={() => onChange(rows.filter((_, j) => j !== i))}
                >
                  <TrashIcon />
                </Button>
              </div>
              <SchemaFields
                fields={field.fields}
                values={row}
                onChange={(next) => onChange(rows.map((r, j) => (j === i ? next : r)))}
                errors={errors}
                disabled={disabled}
                path={`${path}.${i}`}
              />
            </div>
          ))}
          {canAdd ? (
            <div>
              <Button variant="outline" size="sm" disabled={disabled} onClick={() => onChange([...rows, initialValues(field.fields)])}>
                <PlusIcon />
                Add {itemLabel.toLowerCase()}
              </Button>
            </div>
          ) : null}
          {error ? (
            <p className="ob-field-error" role="alert">
              {error}
            </p>
          ) : null}
        </fieldset>
      );
    }
    case "json":
      return (
        <Field {...common} id={id} hint={common.hint ?? "JSON"}>
          <Textarea className="ob-mono" rows={4} value={typeof value === "string" ? value : ""} onChange={(e) => onChange(e.currentTarget.value)} spellCheck={false} />
        </Field>
      );
  }
}
