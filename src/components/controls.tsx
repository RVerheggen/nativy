// Basic controls: Button, IconButton, Input, Textarea, Select, Checkbox,
// Switch, SegmentedControl, Field, Badge, Card, Tooltip (Design.md §10).

import {
  forwardRef,
  useId,
  type ButtonHTMLAttributes,
  type InputHTMLAttributes,
  type ReactNode,
  type SelectHTMLAttributes,
  type TextareaHTMLAttributes,
} from "react";
import { AlertCircle, AlertTriangle } from "lucide-react";

type ButtonVariant = "primary" | "secondary" | "ghost" | "danger" | "danger-ghost";
type Size = "sm" | "md" | "lg";

const cx = (...classes: (string | false | null | undefined)[]) => classes.filter(Boolean).join(" ");

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: Size;
  icon?: ReactNode;
  loading?: boolean;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { variant = "secondary", size = "md", icon, loading, children, className, disabled, type = "button", ...rest },
  ref,
) {
  return (
    <button
      ref={ref}
      type={type}
      className={cx("btn", `btn--${variant}`, size !== "md" && `btn--${size}`, className)}
      disabled={disabled || loading}
      aria-busy={loading || undefined}
      {...rest}
    >
      {loading ? <span className="btn__spinner" aria-hidden /> : icon}
      {children}
    </button>
  );
});

export interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  /** Required: icon-only controls need an accessible name. */
  label: string;
  size?: "sm" | "md";
  bordered?: boolean;
  tooltip?: boolean;
  tooltipBelow?: boolean;
}

export const IconButton = forwardRef<HTMLButtonElement, IconButtonProps>(function IconButton(
  { label, size = "md", bordered, tooltip = true, tooltipBelow, children, className, type = "button", ...rest },
  ref,
) {
  const button = (
    <button
      ref={ref}
      type={type}
      aria-label={label}
      className={cx("icon-btn", size === "sm" && "icon-btn--sm", bordered && "icon-btn--bordered", className)}
      {...rest}
    >
      {children}
    </button>
  );
  if (!tooltip) return button;
  return (
    <span className="tooltip-anchor">
      {button}
      <span className={cx("tooltip", tooltipBelow && "tooltip--below")} aria-hidden>
        {label}
      </span>
    </span>
  );
});

export function Tooltip({ text, children, below }: { text: string; children: ReactNode; below?: boolean }) {
  const id = useId();
  return (
    <span className="tooltip-anchor" aria-describedby={id}>
      {children}
      <span id={id} role="tooltip" className={cx("tooltip", below && "tooltip--below")}>
        {text}
      </span>
    </span>
  );
}

export interface FieldMessage {
  severity: "error" | "warning";
  message: string;
}

/** Label + control + help + messages, wired with ids for assistive tech. */
export function Field({
  label,
  help,
  messages = [],
  badge,
  children,
  htmlFor,
}: {
  label: string;
  help?: ReactNode;
  messages?: FieldMessage[];
  badge?: ReactNode;
  htmlFor: string;
  children: ReactNode;
}) {
  return (
    <div className="field">
      <div className="field__label-row">
        <label className="field__label" htmlFor={htmlFor}>
          {label}
        </label>
        {badge}
      </div>
      {children}
      {help && (
        <p className="field__help" id={`${htmlFor}-help`}>
          {help}
        </p>
      )}
      <FieldMessages id={`${htmlFor}-msg`} messages={messages} />
    </div>
  );
}

export function FieldMessages({ id, messages }: { id?: string; messages: FieldMessage[] }) {
  if (!messages.length) return null;
  return (
    <div id={id} className="stack stack--sm" role={messages.some((m) => m.severity === "error") ? "alert" : undefined}>
      {messages.map((m, i) => (
        <p key={i} className={`field__message field__message--${m.severity}`}>
          {m.severity === "error" ? <AlertCircle size={13} aria-hidden /> : <AlertTriangle size={13} aria-hidden />}
          <span>
            <span className="sr-only">{m.severity === "error" ? "Error: " : "Warning: "}</span>
            {m.message}
          </span>
        </p>
      ))}
    </div>
  );
}

/** aria props tying a control to its Field's help and messages. */
export function describedBy(id: string, hasHelp: boolean, messages: FieldMessage[]) {
  const ids = [hasHelp && `${id}-help`, messages.length > 0 && `${id}-msg`].filter(Boolean).join(" ");
  return {
    "aria-describedby": ids || undefined,
    "aria-invalid": messages.some((m) => m.severity === "error") || undefined,
  };
}

export const Input = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement> & { mono?: boolean }>(
  function Input({ className, mono, ...rest }, ref) {
    return <input ref={ref} className={cx("input", mono && "input--mono", className)} spellCheck={false} {...rest} />;
  },
);

export const Textarea = forwardRef<HTMLTextAreaElement, TextareaHTMLAttributes<HTMLTextAreaElement> & { mono?: boolean }>(
  function Textarea({ className, mono, ...rest }, ref) {
    return <textarea ref={ref} className={cx("textarea", mono && "textarea--mono", className)} spellCheck={false} {...rest} />;
  },
);

export function Select({
  options,
  className,
  ...rest
}: SelectHTMLAttributes<HTMLSelectElement> & { options: { value: string; label: string }[] }) {
  return (
    <select className={cx("select", className)} {...rest}>
      {options.map((o) => (
        <option key={o.value} value={o.value}>
          {o.label}
        </option>
      ))}
    </select>
  );
}

export function Checkbox({
  checked,
  onChange,
  label,
  description,
  disabled,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label: ReactNode;
  description?: ReactNode;
  disabled?: boolean;
}) {
  return (
    <label className="checkbox">
      <input type="checkbox" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      <span className="checkbox__text">
        <span>{label}</span>
        {description && <span className="field__help">{description}</span>}
      </span>
    </label>
  );
}

export function Switch({
  checked,
  onChange,
  label,
  id,
  disabled,
  describedById,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label: string;
  id?: string;
  disabled?: boolean;
  describedById?: string;
}) {
  return (
    <button
      id={id}
      type="button"
      role="switch"
      className="switch"
      aria-checked={checked}
      aria-label={label}
      aria-describedby={describedById}
      disabled={disabled}
      onClick={() => onChange(!checked)}
    />
  );
}

/** A switch with its label and description on the right, the row clickable. */
export function SwitchRow({
  checked,
  onChange,
  label,
  description,
  badge,
  disabled,
  id,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label: string;
  description?: ReactNode;
  badge?: ReactNode;
  disabled?: boolean;
  id: string;
}) {
  return (
    <div className="switch-row" onClick={() => !disabled && onChange(!checked)}>
      <Switch
        id={id}
        checked={checked}
        onChange={() => {
          /* the row's click handles it */
        }}
        label={label}
        disabled={disabled}
        describedById={description ? `${id}-desc` : undefined}
      />
      <span className="switch-row__text">
        <span className="switch-row__label">
          {label}
          {badge}
        </span>
        {description && (
          <span className="field__help" id={`${id}-desc`}>
            {description}
          </span>
        )}
      </span>
    </div>
  );
}

export function SegmentedControl<T extends string>({
  value,
  onChange,
  options,
  label,
}: {
  value: T;
  onChange: (v: T) => void;
  options: { value: T; label: string; icon?: ReactNode }[];
  label: string;
}) {
  const move = (dir: 1 | -1) => {
    const i = options.findIndex((o) => o.value === value);
    const next = options[(i + dir + options.length) % options.length];
    if (next) onChange(next.value);
  };
  return (
    <div
      className="segmented"
      role="radiogroup"
      aria-label={label}
      onKeyDown={(e) => {
        if (e.key === "ArrowRight" || e.key === "ArrowDown") {
          e.preventDefault();
          move(1);
        } else if (e.key === "ArrowLeft" || e.key === "ArrowUp") {
          e.preventDefault();
          move(-1);
        }
      }}
    >
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={o.value === value}
          tabIndex={o.value === value ? 0 : -1}
          onClick={() => onChange(o.value)}
          ref={(el) => {
            if (el && o.value === value && el.parentElement?.contains(document.activeElement)) el.focus();
          }}
        >
          {o.icon}
          {o.label}
        </button>
      ))}
    </div>
  );
}

export type BadgeTone = "neutral" | "primary" | "success" | "warning" | "danger" | "info";

export function Badge({ tone = "neutral", icon, children }: { tone?: BadgeTone; icon?: ReactNode; children: ReactNode }) {
  return (
    <span className={cx("badge", tone !== "neutral" && `badge--${tone}`)}>
      {icon}
      {children}
    </span>
  );
}

export function Card({
  title,
  actions,
  children,
  padded,
  className,
  bodyless,
}: {
  title?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
  padded?: boolean;
  className?: string;
  bodyless?: boolean;
}) {
  return (
    <section className={cx("card", padded && "card--padded", className)}>
      {title && (
        <header className="card__header">
          <h2 className="card__title">{title}</h2>
          {actions}
        </header>
      )}
      {bodyless || padded ? children : <div className="card__body">{children}</div>}
    </section>
  );
}

export function Callout({
  tone = "info",
  icon,
  title,
  children,
}: {
  tone?: "info" | "warning" | "danger";
  icon: ReactNode;
  title?: string;
  children: ReactNode;
}) {
  return (
    <div className={`callout callout--${tone}`} role={tone === "danger" ? "alert" : undefined}>
      {icon}
      <div>
        {title && <p className="callout__title">{title}</p>}
        <div>{children}</div>
      </div>
    </div>
  );
}

export function Kbd({ children }: { children: ReactNode }) {
  return <kbd className="kbd">{children}</kbd>;
}
