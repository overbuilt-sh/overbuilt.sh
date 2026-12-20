import {
  createContext,
  useContext,
  useId,
  useState,
  type InputHTMLAttributes,
  type LabelHTMLAttributes,
  type ReactNode,
  type Ref,
  type SelectHTMLAttributes,
  type TextareaHTMLAttributes,
} from "react";
import { cx } from "../cx";
import { AlertCircleIcon, ChevronDownIcon, EyeIcon, EyeOffIcon } from "../icons";

/*
 * Field wires a label, hint and error to the control inside it: the control
 * reads its id and aria attributes from context, so callers never thread ids.
 */

interface FieldContextValue {
  id: string;
  describedBy: string | undefined;
  invalid: boolean;
  required: boolean;
  disabled: boolean;
}

const FieldContext = createContext<FieldContextValue | null>(null);

export function useFieldControl(props: {
  id?: string | undefined;
  "aria-describedby"?: string | undefined;
  "aria-invalid"?: boolean | "true" | "false" | "grammar" | "spelling" | undefined;
  required?: boolean | undefined;
  disabled?: boolean | undefined;
}) {
  const field = useContext(FieldContext);
  const invalid = props["aria-invalid"] ?? (field?.invalid ? true : undefined);
  return {
    id: props.id ?? field?.id,
    "aria-describedby": cx(field?.describedBy, props["aria-describedby"]) || undefined,
    "aria-invalid": invalid,
    required: props.required ?? (field?.required || undefined),
    disabled: props.disabled ?? (field?.disabled || undefined),
  };
}

export interface FieldProps {
  label?: ReactNode;
  hint?: ReactNode;
  error?: ReactNode;
  required?: boolean;
  /** Shows "Optional" beside the label. */
  optional?: boolean;
  disabled?: boolean;
  /** Content aligned to the right of the label, e.g. a "Forgot password?" link. */
  labelAside?: ReactNode;
  id?: string;
  className?: string;
  children: ReactNode;
}

export function Field({ label, hint, error, required, optional, disabled, labelAside, id, className, children }: FieldProps) {
  const autoId = useId();
  const controlId = id ?? `f${autoId}`;
  const hintId = hint ? `${controlId}-hint` : undefined;
  const errorId = error ? `${controlId}-error` : undefined;
  const value: FieldContextValue = {
    id: controlId,
    describedBy: cx(hintId, errorId) || undefined,
    invalid: Boolean(error),
    required: Boolean(required),
    disabled: Boolean(disabled),
  };
  return (
    <FieldContext.Provider value={value}>
      <div className={cx("ob-field", className)}>
        {label || labelAside ? (
          <div className="ob-field-label-row">
            {label ? (
              <Label htmlFor={controlId} data-disabled={disabled || undefined}>
                {label}
                {optional ? <span className="ob-field-optional"> (optional)</span> : null}
              </Label>
            ) : (
              <span />
            )}
            {labelAside}
          </div>
        ) : null}
        {children}
        {hint ? (
          <p id={hintId} className="ob-field-hint">
            {hint}
          </p>
        ) : null}
        {error ? (
          <p id={errorId} className="ob-field-error" role="alert">
            <AlertCircleIcon />
            <span>{error}</span>
          </p>
        ) : null}
      </div>
    </FieldContext.Provider>
  );
}

export function Label({ className, ...rest }: LabelHTMLAttributes<HTMLLabelElement> & { "data-disabled"?: boolean }) {
  return <label className={cx("ob-label", className)} {...rest} />;
}

export interface InputProps extends InputHTMLAttributes<HTMLInputElement> {
  ref?: Ref<HTMLInputElement>;
}

export function Input({ className, ...rest }: InputProps) {
  const control = useFieldControl(rest);
  return <input className={cx("ob-input", className)} {...rest} {...control} />;
}

/** A password input with a show/hide toggle. */
export function PasswordInput({ className, ...rest }: Omit<InputProps, "type">) {
  const [visible, setVisible] = useState(false);
  const control = useFieldControl(rest);
  return (
    <div className="ob-input-group">
      <input className={cx("ob-input", className)} type={visible ? "text" : "password"} {...rest} {...control} />
      <button
        type="button"
        className="ob-input-addon ob-button"
        data-variant="ghost"
        data-size="icon-sm"
        onClick={() => setVisible((v) => !v)}
        aria-label={visible ? "Hide password" : "Show password"}
        aria-pressed={visible}
        style={{ height: "1.75rem", width: "1.75rem" }}
      >
        {visible ? <EyeOffIcon /> : <EyeIcon />}
      </button>
    </div>
  );
}

export interface TextareaProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
  ref?: Ref<HTMLTextAreaElement>;
}

export function Textarea({ className, ...rest }: TextareaProps) {
  const control = useFieldControl(rest);
  return <textarea className={cx("ob-textarea", className)} {...rest} {...control} />;
}

export interface SelectOption {
  value: string;
  label: string;
  disabled?: boolean;
}

export interface SelectProps extends SelectHTMLAttributes<HTMLSelectElement> {
  options?: SelectOption[];
  placeholder?: string;
  ref?: Ref<HTMLSelectElement>;
}

/** A styled native select, so keyboard and screen-reader behavior come from the platform. */
export function Select({ className, options, placeholder, children, ...rest }: SelectProps) {
  const control = useFieldControl(rest);
  return (
    <div className="ob-select-wrap">
      <select className={cx("ob-select", className)} {...rest} {...control}>
        {placeholder !== undefined ? (
          <option value="" disabled>
            {placeholder}
          </option>
        ) : null}
        {options?.map((o) => (
          <option key={o.value} value={o.value} disabled={o.disabled}>
            {o.label}
          </option>
        ))}
        {children}
      </select>
      <ChevronDownIcon />
    </div>
  );
}

export interface CheckboxProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "type"> {
  label?: ReactNode;
  description?: ReactNode;
  indeterminate?: boolean;
  ref?: Ref<HTMLInputElement>;
}

export function Checkbox({ label, description, className, indeterminate, disabled, ref, ...rest }: CheckboxProps) {
  const input = (
    <input
      type="checkbox"
      className={cx("ob-checkbox", !label && className)}
      disabled={disabled}
      ref={(el) => {
        if (el) el.indeterminate = Boolean(indeterminate);
        if (typeof ref === "function") ref(el);
        else if (ref) ref.current = el;
      }}
      {...rest}
    />
  );
  if (!label) return input;
  return (
    <label className={cx("ob-check", className)} data-disabled={disabled || undefined}>
      {input}
      <span className="ob-check-text">
        <span>{label}</span>
        {description ? <span className="ob-check-description">{description}</span> : null}
      </span>
    </label>
  );
}

export interface SwitchProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "type" | "onChange"> {
  label?: ReactNode;
  description?: ReactNode;
  onCheckedChange?: (checked: boolean) => void;
  onChange?: InputHTMLAttributes<HTMLInputElement>["onChange"];
}

/** A toggle: a checkbox with role="switch", so it's announced as on/off. */
export function Switch({ label, description, className, onCheckedChange, onChange, disabled, ...rest }: SwitchProps) {
  const control = useFieldControl({ ...rest, disabled });
  const input = (
    <input
      type="checkbox"
      role="switch"
      className={cx("ob-switch", !label && className)}
      onChange={(e) => {
        onChange?.(e);
        onCheckedChange?.(e.currentTarget.checked);
      }}
      {...rest}
      {...control}
    />
  );
  if (!label) return input;
  return (
    <label className={cx("ob-check", className)} data-disabled={disabled || undefined} style={{ alignItems: "center" }}>
      {input}
      <span className="ob-check-text">
        <span>{label}</span>
        {description ? <span className="ob-check-description">{description}</span> : null}
      </span>
    </label>
  );
}
