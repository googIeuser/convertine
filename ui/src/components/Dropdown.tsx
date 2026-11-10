import * as Select from '@radix-ui/react-select';
import { Check, ChevronDown } from 'lucide-react';

export default function Dropdown({
  value,
  onChange,
  items,
  label,
}: {
  value: string;
  onChange: (s: string) => void;
  items: { value: string; label: string }[];
  label: string;
}) {
  return (
    <Select.Root value={value} onValueChange={onChange}>
      <Select.Trigger className="select" aria-label={label}>
        <Select.Value placeholder={label} />
        <Select.Icon className="select-icon">
          <ChevronDown size={18} strokeWidth={2} />
        </Select.Icon>
      </Select.Trigger>
      <Select.Portal>
        <Select.Content className="select-menu" position="popper" sideOffset={6}>
          <Select.Viewport>
            {items.map((i) => (
              <Select.Item key={i.value} value={i.value} className="select-item">
                <Select.ItemText>{i.label}</Select.ItemText>
                <Select.ItemIndicator className="select-check">
                  <Check size={18} />
                </Select.ItemIndicator>
              </Select.Item>
            ))}
          </Select.Viewport>
        </Select.Content>
      </Select.Portal>
    </Select.Root>
  );
}
