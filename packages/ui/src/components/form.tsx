import {
  Children,
  createContext,
  isValidElement,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
  type HTMLAttributes,
  type InputHTMLAttributes,
  type KeyboardEvent,
  type LabelHTMLAttributes,
  type ReactNode,
  type Ref,
  type TextareaHTMLAttributes,
} from "react";
import { cx } from "../cx";
import { AlertCircleIcon, CheckIcon, ChevronDownIcon, EyeIcon, EyeOffIcon } from "../icons";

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

/** What onChange receives: shaped like a change event, so `e.currentTarget.value` works. */
export interface SelectChangeEvent {
  currentTarget: { value: string };
  target: { value: string };
}

export interface SelectProps extends Omit<HTMLAttributes<HTMLButtonElement>, "onChange" | "defaultValue" | "children"> {
  value?: string;
  defaultValue?: string;
  onChange?: (e: SelectChangeEvent) => void;
  options?: SelectOption[];
  /** Shown when nothing is chosen. */
  placeholder?: string;
  /** <option> elements, as with a native select. */
  children?: ReactNode;
  name?: string;
  disabled?: boolean;
  required?: boolean;
  ref?: Ref<HTMLButtonElement>;
}

/** <option> children (in fragments and arrays too) as options. */
function optionsFrom(children: ReactNode): SelectOption[] {
  const found: SelectOption[] = [];
  Children.forEach(children, (child) => {
    if (!isValidElement(child)) return;
    const props = child.props as { value?: unknown; children?: ReactNode; disabled?: boolean };
    if (child.type === "option") {
      const label = Children.toArray(props.children).join("");
      found.push({ value: String(props.value ?? label), label, disabled: props.disabled });
    } else if (props.children) {
      found.push(...optionsFrom(props.children));
    }
  });
  return found;
}

/*
 * A select drawn by us, not the platform: a button (role="combobox") opening a
 * listbox, per the WAI-ARIA APG "select-only combobox". Focus stays on the
 * button; arrows, Home/End and typing move the highlight; Enter or Space
 * chooses; Escape closes.
 */
export function Select({
  className,
  options,
  placeholder,
  children,
  value: controlled,
  defaultValue,
  onChange,
  name,
  ref,
  onKeyDown,
  onClick,
  onBlur,
  ...rest
}: SelectProps) {
  const control = useFieldControl(rest);
  const all = [...(options ?? []), ...optionsFrom(children)];
  const [uncontrolled, setUncontrolled] = useState(defaultValue ?? "");
  const value = controlled ?? uncontrolled;
  const selected = all.find((o) => o.value === value);
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const [above, setAbove] = useState(false);
  const wrapRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<HTMLUListElement>(null);
  const typed = useRef({ text: "", at: 0 });
  const listId = useId();
  const optionId = (i: number) => `${listId}-${i}`;

  const enabled = (i: number) => i >= 0 && i < all.length && !all[i]!.disabled;
  const step = (from: number, dir: 1 | -1) => {
    for (let i = from + dir; i >= 0 && i < all.length; i += dir) if (enabled(i)) return i;
    return from;
  };
  const first = () => step(-1, 1);
  const last = () => step(all.length, -1);

  const show = (at?: number) => {
    if (control.disabled) return;
    const current = all.findIndex((o) => o.value === value);
    setActive(at ?? (enabled(current) ? current : first()));
    // Open upward when there isn't room below.
    const rect = wrapRef.current?.getBoundingClientRect();
    if (rect) setAbove(window.innerHeight - rect.bottom < Math.min(all.length * 34 + 16, 280) && rect.top > window.innerHeight - rect.bottom);
    setOpen(true);
  };
  const choose = (i: number) => {
    if (!enabled(i)) return;
    const next = all[i]!.value;
    setOpen(false);
    if (next === value) return;
    if (controlled === undefined) setUncontrolled(next);
    onChange?.({ currentTarget: { value: next }, target: { value: next } });
  };

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: PointerEvent) => {
      if (!wrapRef.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  }, [open]);

  useEffect(() => {
    if (open && active >= 0) listRef.current?.querySelector(`#${CSS.escape(optionId(active))}`)?.scrollIntoView({ block: "nearest" });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, active]);

  const typeAhead = (key: string) => {
    const now = Date.now();
    typed.current = { text: (now - typed.current.at > 700 ? "" : typed.current.text) + key.toLowerCase(), at: now };
    const text = typed.current.text;
    const start = open ? active : all.findIndex((o) => o.value === value);
    const order = [...all.keys()].map((k) => (k + start + (text.length === 1 ? 1 : 0)) % all.length);
    const hit = order.find((i) => enabled(i) && all[i]!.label.toLowerCase().startsWith(text));
    if (hit === undefined) return;
    if (open) setActive(hit);
    else choose(hit);
  };

  const keyDown = (e: KeyboardEvent<HTMLButtonElement>) => {
    onKeyDown?.(e);
    if (e.defaultPrevented) return;
    const handled = () => e.preventDefault();
    if (!open) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) {
        handled();
        show();
      } else if (e.key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey) {
        typeAhead(e.key);
      }
      return;
    }
    switch (e.key) {
      case "ArrowDown":
        handled();
        setActive((a) => (e.altKey ? a : step(a, 1)));
        break;
      case "ArrowUp":
        handled();
        if (e.altKey) choose(active);
        else setActive((a) => step(a, -1));
        break;
      case "Home":
      case "PageUp":
        handled();
        setActive(first());
        break;
      case "End":
      case "PageDown":
        handled();
        setActive(last());
        break;
      case "Enter":
      case " ":
        handled();
        if (e.key === " " && Date.now() - typed.current.at < 700) typeAhead(" ");
        else choose(active);
        break;
      case "Escape":
        handled();
        setOpen(false);
        break;
      case "Tab":
        choose(active);
        break;
      default:
        if (e.key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey) typeAhead(e.key);
    }
  };

  return (
    <div className="ob-select-wrap" ref={wrapRef}>
      <button
        type="button"
        role="combobox"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={listId}
        aria-activedescendant={open && active >= 0 ? optionId(active) : undefined}
        aria-required={control.required}
        className={cx("ob-select", className)}
        data-placeholder={selected ? undefined : true}
        ref={ref}
        {...rest}
        id={control.id}
        aria-describedby={control["aria-describedby"]}
        aria-invalid={control["aria-invalid"]}
        disabled={control.disabled}
        onClick={(e) => {
          onClick?.(e);
          if (!e.defaultPrevented) (open ? setOpen(false) : show());
        }}
        onKeyDown={keyDown}
        onBlur={(e) => {
          onBlur?.(e);
          if (!wrapRef.current?.contains(e.relatedTarget as Node | null)) setOpen(false);
        }}
      >
        <span className="ob-select-value">{selected?.label ?? placeholder ?? "\u00a0"}</span>
      </button>
      <ChevronDownIcon />
      {name !== undefined ? <input type="hidden" name={name} value={value} /> : null}
      <ul
        ref={listRef}
        id={listId}
        role="listbox"
        aria-labelledby={control.id}
        className="ob-menu ob-listbox"
        data-align="start"
        data-side={above ? "top" : "bottom"}
        hidden={!open}
        tabIndex={-1}
      >
        {all.map((o, i) => (
          <li
            key={`${o.value}:${i}`}
            id={optionId(i)}
            role="option"
            aria-selected={o.value === value}
            aria-disabled={o.disabled || undefined}
            className="ob-menu-item ob-listbox-option"
            data-highlighted={i === active || undefined}
            onPointerMove={() => enabled(i) && active !== i && setActive(i)}
            // Keep focus on the button.
            onPointerDown={(e) => e.preventDefault()}
            onClick={() => choose(i)}
          >
            <span className="ob-listbox-label">{o.label}</span>
            {o.value === value ? <CheckIcon /> : null}
          </li>
        ))}
      </ul>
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
