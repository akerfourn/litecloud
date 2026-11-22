import { locale } from './language';
import { useEffect, useId, useRef, useState } from 'preact/hooks';
import { Icon } from './icons';

export interface SelectOption<Value extends string> {
  value: Value;
  label: string;
}

interface SelectProps<Value extends string> {
  label: string;
  value: Value;
  options: readonly SelectOption<Value>[];
  onChange: (value: Value) => void;
}

export function Select<Value extends string>({
  label,
  value,
  options,
  onChange,
}: SelectProps<Value>) {
  const id = useId();
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const selected = Math.max(
    0,
    options.findIndex((option) => option.value === value),
  );
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(selected);
  useEffect(() => {
    if (!open) return;
    function outside(event: Event) {
      if (event.target instanceof Node && root.current?.contains(event.target) !== true)
        setOpen(false);
    }
    document.addEventListener('pointerdown', outside);
    document.addEventListener('focusin', outside);
    return () => {
      document.removeEventListener('pointerdown', outside);
      document.removeEventListener('focusin', outside);
    };
  }, [open]);
  function toggle() {
    setActive(selected);
    setOpen((current) => !current);
  }
  function choose(index: number) {
    const option = options[index];
    if (option === undefined) return;
    onChange(option.value);
    setOpen(false);
    trigger.current?.focus();
  }
  function keyboard(event: KeyboardEvent) {
    const last = options.length - 1;
    if (event.key === 'Tab') {
      setOpen(false);
      return;
    }
    if (event.key === 'Escape' && open) {
      event.preventDefault();
      event.stopPropagation();
      setOpen(false);
      return;
    }
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      if (open) choose(active);
      else toggle();
      return;
    }
    let next: number;
    if (event.key === 'ArrowDown') next = Math.min(last, active + 1);
    else if (event.key === 'ArrowUp') next = Math.max(0, active - 1);
    else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = last;
    else if (event.key.length === 1 && !event.ctrlKey && !event.altKey && !event.metaKey) {
      const match = options.findIndex((option) =>
        option.label.toLocaleLowerCase(locale()).startsWith(event.key.toLocaleLowerCase(locale())),
      );
      if (match < 0) return;
      next = match;
    } else return;
    event.preventDefault();
    if (!open && (event.key === 'ArrowDown' || event.key === 'ArrowUp')) next = selected;
    setActive(next);
    setOpen(true);
  }
  let list = null;
  let activeDescendant: string | undefined;
  if (open) {
    activeDescendant = `${id}-${active}`;
    list = (
      <div className="select-options" role="listbox" id={id} aria-label={label}>
        {options.map((option, index) => (
          <SelectItem
            key={option.value}
            id={`${id}-${index}`}
            option={option}
            selected={option.value === value}
            active={index === active}
            index={index}
            onChoose={choose}
            onActive={setActive}
          />
        ))}
      </div>
    );
  }
  return (
    <div className="select" ref={root}>
      <button
        type="button"
        className="select-trigger"
        ref={trigger}
        role="combobox"
        aria-label={label}
        aria-expanded={open}
        aria-controls={id}
        aria-haspopup="listbox"
        aria-activedescendant={activeDescendant}
        onClick={toggle}
        onKeyDown={keyboard}
      >
        <span>{options[selected]?.label}</span>
        <Icon name="chevron" />
      </button>
      {list}
    </div>
  );
}

function SelectItem<Value extends string>({
  id,
  option,
  selected,
  active,
  index,
  onChoose,
  onActive,
}: {
  id: string;
  option: SelectOption<Value>;
  selected: boolean;
  active: boolean;
  index: number;
  onChoose: (index: number) => void;
  onActive: (index: number) => void;
}) {
  function choose() {
    onChoose(index);
  }
  function hover() {
    onActive(index);
  }
  function keepFocus(event: PointerEvent) {
    event.preventDefault();
  }
  return (
    <div
      id={id}
      role="option"
      aria-selected={selected}
      data-active={active}
      onClick={choose}
      onPointerMove={hover}
      onPointerDown={keepFocus}
    >
      <span>{option.label}</span>
      <Icon name="check" />
    </div>
  );
}
