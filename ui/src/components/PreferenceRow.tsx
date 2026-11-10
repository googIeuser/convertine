import { useEffect, useState, type ReactNode } from 'react';

export function NumberField({
  value,
  min,
  max,
  label,
  onChange,
}: {
  value: number;
  min: number;
  max: number;
  label: string;
  onChange: (value: number) => void;
}) {
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  const commit = () => {
    const parsed = Math.round(Number(text));
    const next =
      text.trim() !== '' && Number.isFinite(parsed) ? Math.min(max, Math.max(min, parsed)) : value;
    setText(String(next));
    if (next !== value) onChange(next);
  };
  return (
    <input
      type="number"
      className="number-input"
      min={min}
      max={max}
      aria-label={label}
      value={text}
      onChange={(e) => setText(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === 'Enter') commit();
      }}
    />
  );
}

export function PreferenceToggle({
  checked,
  onChange,
  disabled = false,
  'aria-label': ariaLabel,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  'aria-label'?: string;
}) {
  return (
    <label className={`preference-toggle ${disabled ? 'disabled' : ''}`}>
      <input
        type="checkbox"
        role="switch"
        checked={checked}
        disabled={disabled}
        aria-label={ariaLabel}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span className="preference-toggle-slider" />
    </label>
  );
}

export default function PreferenceRow({
  title,
  hint,
  children,
  className = '',
}: {
  title: ReactNode;
  hint?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <div className={`preference-row ${className}`.trim()}>
      <div className="preference-info">
        <h3>{title}</h3>
        {hint && <p>{hint}</p>}
      </div>
      <div className="preference-control">{children}</div>
    </div>
  );
}
