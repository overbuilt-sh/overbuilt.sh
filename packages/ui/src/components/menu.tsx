import {
  cloneElement,
  createContext,
  useCallback,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type Ref,
  type ReactElement,
  type ReactNode,
} from "react";
import { cx } from "../cx";

/*
 * A menu button (WAI-ARIA APG pattern): the trigger opens a role="menu",
 * arrow keys and Home/End move between items, typing a letter jumps to the
 * next item starting with it, Escape or Tab closes and returns focus.
 */

interface MenuContextValue {
  close: (restoreFocus?: boolean) => void;
}

const MenuContext = createContext<MenuContextValue | null>(null);

type TriggerProps = {
  id?: string;
  onClick?: (e: MouseEvent<HTMLElement>) => void;
  onKeyDown?: (e: KeyboardEvent<HTMLElement>) => void;
  "aria-haspopup"?: "menu";
  "aria-expanded"?: boolean;
  "aria-controls"?: string;
  ref?: Ref<HTMLElement>;
};

export interface DropdownMenuProps {
  /** The button that opens the menu; it receives the aria attributes and handlers. */
  trigger: ReactElement<TriggerProps>;
  children: ReactNode;
  align?: "start" | "end";
  side?: "bottom" | "top";
  className?: string;
  label?: string;
}

function items(menu: HTMLElement | null): HTMLElement[] {
  if (!menu) return [];
  return Array.from(menu.querySelectorAll<HTMLElement>(':is([role="menuitem"], [role="menuitemradio"]):not([aria-disabled="true"])'));
}

export function DropdownMenu({ trigger, children, align = "start", side = "bottom", className, label }: DropdownMenuProps) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLElement | null>(null);
  const focusOnOpen = useRef<"first" | "last">("first");
  const menuId = useId();
  const triggerId = useId();

  const close = useCallback((restoreFocus = true) => {
    setOpen(false);
    if (restoreFocus) triggerRef.current?.focus();
  }, []);

  useEffect(() => {
    if (!open) return;
    const list = items(menuRef.current);
    (focusOnOpen.current === "last" ? list[list.length - 1] : list[0])?.focus();
    const onPointerDown = (e: PointerEvent) => {
      if (!rootRef.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  }, [open]);

  const onMenuKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const list = items(menuRef.current);
    const index = list.indexOf(document.activeElement as HTMLElement);
    const focus = (i: number) => list[(i + list.length) % list.length]?.focus();
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        focus(index + 1);
        break;
      case "ArrowUp":
        e.preventDefault();
        focus(index - 1);
        break;
      case "Home":
        e.preventDefault();
        focus(0);
        break;
      case "End":
        e.preventDefault();
        focus(list.length - 1);
        break;
      case "Escape":
        e.preventDefault();
        close();
        break;
      case "Tab":
        close(false);
        break;
      default:
        if (e.key.length === 1 && /\S/.test(e.key)) {
          const char = e.key.toLowerCase();
          const ordered = [...list.slice(index + 1), ...list.slice(0, index + 1)];
          ordered.find((el) => el.textContent?.trim().toLowerCase().startsWith(char))?.focus();
        }
    }
  };

  const triggerElement = cloneElement(trigger, {
    id: trigger.props.id ?? triggerId,
    ref: (el: HTMLElement | null) => {
      triggerRef.current = el;
    },
    "aria-haspopup": "menu",
    "aria-expanded": open,
    "aria-controls": open ? menuId : undefined,
    onClick: (e: MouseEvent<HTMLElement>) => {
      trigger.props.onClick?.(e);
      focusOnOpen.current = "first";
      setOpen((v) => !v);
    },
    onKeyDown: (e: KeyboardEvent<HTMLElement>) => {
      trigger.props.onKeyDown?.(e);
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        focusOnOpen.current = e.key === "ArrowUp" ? "last" : "first";
        setOpen(true);
      }
    },
  });

  return (
    <MenuContext.Provider value={{ close }}>
      <div className={cx("ob-menu-root", className)} ref={rootRef}>
        {triggerElement}
        {open ? (
          <div
            ref={menuRef}
            id={menuId}
            role="menu"
            aria-label={label}
            aria-labelledby={label ? undefined : (trigger.props.id ?? triggerId)}
            className="ob-menu"
            data-align={align}
            data-side={side}
            onKeyDown={onMenuKeyDown}
          >
            {children}
          </div>
        ) : null}
      </div>
    </MenuContext.Provider>
  );
}

export interface DropdownMenuItemProps {
  children: ReactNode;
  icon?: ReactNode;
  shortcut?: ReactNode;
  onSelect?: () => void;
  /** Renders a link instead of a button; navigation is left to onSelect or the href. */
  href?: string;
  variant?: "default" | "destructive";
  disabled?: boolean;
}

export function DropdownMenuItem({ children, icon, shortcut, onSelect, href, variant = "default", disabled }: DropdownMenuItemProps) {
  const ctx = useContext(MenuContext);
  const content = (
    <>
      {icon}
      <span style={{ flex: 1, minWidth: 0 }}>{children}</span>
      {shortcut ? <span className="ob-menu-item-shortcut">{shortcut}</span> : null}
    </>
  );
  const common = {
    role: "menuitem",
    tabIndex: -1,
    className: "ob-menu-item",
    "data-variant": variant,
    "aria-disabled": disabled || undefined,
  } as const;
  if (href) {
    return (
      <a
        {...common}
        href={href}
        onClick={(e) => {
          if (onSelect) {
            e.preventDefault();
            onSelect();
          }
          ctx?.close(false);
        }}
      >
        {content}
      </a>
    );
  }
  return (
    <button
      {...common}
      type="button"
      onClick={() => {
        ctx?.close(false);
        onSelect?.();
      }}
    >
      {content}
    </button>
  );
}

export interface DropdownMenuChoiceOption<T extends string> {
  value: T;
  label: string;
  icon: ReactNode;
}

/**
 * A compact row of icon choices inside a menu (role="menuitemradio"), such as
 * light/dark/system. Choosing keeps the menu open, so the effect is visible.
 */
export function DropdownMenuChoice<T extends string>({
  label,
  options,
  value,
  onChange,
}: {
  label: string;
  options: DropdownMenuChoiceOption<T>[];
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <div className="ob-menu-choice" role="group" aria-label={label}>
      <span className="ob-menu-choice-label">{label}</span>
      <span className="ob-menu-choice-options">
        {options.map((o) => (
          <button
            key={o.value}
            type="button"
            role="menuitemradio"
            tabIndex={-1}
            aria-checked={o.value === value}
            aria-label={o.label}
            title={o.label}
            className="ob-menu-choice-option"
            onClick={() => onChange(o.value)}
          >
            {o.icon}
          </button>
        ))}
      </span>
    </div>
  );
}

export function DropdownMenuLabel({ children }: { children: ReactNode }) {
  return (
    <div className="ob-menu-label" role="presentation">
      {children}
    </div>
  );
}

export function DropdownMenuSeparator() {
  return <div className="ob-menu-separator" role="separator" />;
}
