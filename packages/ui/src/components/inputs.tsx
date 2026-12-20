import { useEffect, useRef, useState, type ClipboardEvent, type KeyboardEvent } from "react";
import { cx } from "../cx";
import { CheckIcon, CopyIcon, EyeIcon, EyeOffIcon, XIcon } from "../icons";
import { Button } from "./button";
import { useFieldControl } from "./form";

/* ---------- Copy field ---------- */

export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    // Clipboard API blocked (insecure context, permissions): fall back to a selection copy.
    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.appendChild(area);
    area.select();
    const ok = document.execCommand("copy");
    area.remove();
    return ok;
  }
}

export interface CopyFieldProps {
  value: string;
  /** Hide the value behind dots until revealed. */
  secret?: boolean;
  onCopy?: () => void;
  id?: string;
  className?: string;
  "aria-label"?: string;
}

export function CopyField({ value, secret = false, onCopy, className, ...rest }: CopyFieldProps) {
  const [copied, setCopied] = useState(false);
  const [revealed, setRevealed] = useState(!secret);
  const control = useFieldControl(rest);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);

  return (
    <div className={cx("ob-copy", className)} data-reveal={secret || undefined}>
      <input
        className="ob-input"
        readOnly
        value={revealed ? value : "•".repeat(Math.min(value.length, 40))}
        onFocus={(e) => revealed && e.currentTarget.select()}
        aria-label={rest["aria-label"]}
        spellCheck={false}
        {...control}
      />
      {secret ? (
        <Button variant="outline" size="icon" onClick={() => setRevealed((v) => !v)} aria-label={revealed ? "Hide value" : "Show value"} aria-pressed={revealed}>
          {revealed ? <EyeOffIcon /> : <EyeIcon />}
        </Button>
      ) : null}
      <Button
        variant="outline"
        onClick={async () => {
          if (await copyText(value)) {
            setCopied(true);
            onCopy?.();
            clearTimeout(timer.current);
            timer.current = setTimeout(() => setCopied(false), 2000);
          }
        }}
        aria-label={copied ? "Copied" : "Copy to clipboard"}
      >
        {copied ? <CheckIcon /> : <CopyIcon />}
        <span aria-hidden="true">{copied ? "Copied" : "Copy"}</span>
      </Button>
      <span className="ob-sr-only" aria-live="polite">
        {copied ? "Copied to clipboard" : ""}
      </span>
    </div>
  );
}

/* ---------- Code input (one-time codes) ---------- */

export interface CodeInputProps {
  value: string;
  onChange: (value: string) => void;
  /** Called once all digits are filled, e.g. to submit. */
  onComplete?: (value: string) => void;
  length?: number;
  disabled?: boolean;
  autoFocus?: boolean;
  invalid?: boolean;
  id?: string;
  "aria-describedby"?: string;
  "aria-label"?: string;
}

export function CodeInput({ value, onChange, onComplete, length = 6, disabled, autoFocus, invalid, ...rest }: CodeInputProps) {
  const refs = useRef<Array<HTMLInputElement | null>>([]);
  const control = useFieldControl({ id: rest.id, "aria-describedby": rest["aria-describedby"], "aria-invalid": invalid || undefined });
  const digits = Array.from({ length }, (_, i) => value[i] ?? "");

  const commit = (next: string, focusIndex: number) => {
    const clean = next.replace(/\D/g, "").slice(0, length);
    onChange(clean);
    refs.current[Math.min(focusIndex, length - 1)]?.focus();
    if (clean.length === length) onComplete?.(clean);
  };

  const onInput = (index: number, raw: string) => {
    const typed = raw.replace(/\D/g, "");
    if (!typed) return;
    if (typed.length > 1) {
      // Autofill (iOS one-time-code) or a fast typist: spread from this slot.
      commit(value.slice(0, index) + typed, index + typed.length);
      return;
    }
    const chars = digits.slice();
    chars[index] = typed;
    commit(chars.join(""), index + 1);
  };

  const onKeyDown = (index: number, e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Backspace") {
      e.preventDefault();
      const chars = digits.slice();
      if (chars[index]) {
        chars[index] = "";
        onChange(chars.join("").slice(0, index) + chars.slice(index + 1).join(""));
      } else if (index > 0) {
        chars[index - 1] = "";
        onChange(chars.slice(0, index - 1).join("") + chars.slice(index).join(""));
        refs.current[index - 1]?.focus();
      }
    } else if (e.key === "ArrowLeft" && index > 0) {
      e.preventDefault();
      refs.current[index - 1]?.focus();
    } else if (e.key === "ArrowRight" && index < length - 1) {
      e.preventDefault();
      refs.current[index + 1]?.focus();
    }
  };

  const onPaste = (e: ClipboardEvent<HTMLInputElement>) => {
    const text = e.clipboardData.getData("text").replace(/\D/g, "");
    if (!text) return;
    e.preventDefault();
    commit(text, text.length);
  };

  const half = length % 2 === 0 ? length / 2 : -1;

  return (
    <div
      className="ob-code"
      role="group"
      aria-label={rest["aria-label"] ?? "Verification code"}
      aria-describedby={control["aria-describedby"]}
      data-invalid={invalid || undefined}
    >
      {digits.map((digit, i) => (
        <span key={i} style={{ display: "contents" }}>
          {i === half ? <span className="ob-code-gap" aria-hidden="true" /> : null}
          <input
            ref={(el) => {
              refs.current[i] = el;
            }}
            id={i === 0 ? control.id : undefined}
            className="ob-code-slot"
            inputMode="numeric"
            pattern="[0-9]*"
            autoComplete={i === 0 ? "one-time-code" : "off"}
            maxLength={i === 0 ? length : 1}
            value={digit}
            disabled={disabled}
            autoFocus={autoFocus && i === 0}
            aria-label={`Digit ${i + 1} of ${length}`}
            aria-invalid={invalid || undefined}
            onChange={(e) => {
              const raw = e.currentTarget.value.replace(/\D/g, "");
              // Typing into a filled slot whose text wasn't selected leaves both digits: keep the new one.
              if (raw.length === 2 && digit) onInput(i, raw[0] === digit ? raw.slice(1) : raw.slice(0, 1));
              else onInput(i, raw);
            }}
            onKeyDown={(e) => onKeyDown(i, e)}
            onPaste={onPaste}
            onFocus={(e) => e.currentTarget.select()}
          />
        </span>
      ))}
    </div>
  );
}

/* ---------- Tag input (lists of strings) ---------- */

export interface TagInputProps {
  value: string[];
  onChange: (value: string[]) => void;
  placeholder?: string;
  id?: string;
  disabled?: boolean;
  invalid?: boolean;
  max?: number;
  "aria-describedby"?: string;
}

/** Type a value and press Enter or comma to add it; Backspace in the empty input removes the last. */
export function TagInput({ value, onChange, placeholder = "Type and press Enter", disabled, invalid, max, ...rest }: TagInputProps) {
  const [draft, setDraft] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);
  const control = useFieldControl({ id: rest.id, "aria-describedby": rest["aria-describedby"], "aria-invalid": invalid || undefined });

  const add = (raw: string) => {
    const parts = raw
      .split(/[,\n]/)
      .map((s) => s.trim())
      .filter((s) => s && !value.includes(s));
    if (parts.length === 0) return;
    const next = [...value, ...parts];
    onChange(max ? next.slice(0, max) : next);
    setDraft("");
  };

  return (
    <div className="ob-tags" data-invalid={control["aria-invalid"] || undefined} onClick={() => inputRef.current?.focus()}>
      {value.map((tag) => (
        <span className="ob-tag" key={tag}>
          <span title={tag}>{tag}</span>
          <button type="button" aria-label={`Remove ${tag}`} disabled={disabled} onClick={() => onChange(value.filter((t) => t !== tag))}>
            <XIcon />
          </button>
        </span>
      ))}
      <input
        {...control}
        ref={inputRef}
        value={draft}
        disabled={disabled || (max !== undefined && value.length >= max)}
        placeholder={value.length === 0 ? placeholder : ""}
        onChange={(e) => setDraft(e.currentTarget.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === ",") {
            e.preventDefault();
            add(draft);
          } else if (e.key === "Backspace" && !draft && value.length > 0) {
            onChange(value.slice(0, -1));
          }
        }}
        onBlur={() => add(draft)}
        onPaste={(e) => {
          const text = e.clipboardData.getData("text");
          if (/[,\n]/.test(text)) {
            e.preventDefault();
            add(text);
          }
        }}
      />
    </div>
  );
}
