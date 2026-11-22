import {
  isLanguage,
  setBrowserLanguage,
  translate,
  useBrowserLanguage,
  useLanguage,
  type Language,
} from './language';

export function LanguageOptions() {
  return (
    <>
      <option value="en" lang="en">
        English
      </option>
      <option value="fr" lang="fr">
        Français
      </option>
    </>
  );
}

interface LanguageSelectProps {
  label: string;
  value: Language | null;
  defaultLanguage: Language;
  disabled?: boolean;
  onChange: (language: Language | null) => void;
}

export function LanguageSelect({
  label,
  value,
  defaultLanguage,
  disabled = false,
  onChange,
}: LanguageSelectProps) {
  useLanguage();
  function change(event: Event) {
    const choice = (event.currentTarget as HTMLSelectElement).value;
    if (choice === '') onChange(null);
    else if (isLanguage(choice)) onChange(choice);
  }
  const defaultLabel =
    defaultLanguage === 'fr'
      ? translate('Instance default (FR)', 'Défaut instance (FR)')
      : translate('Instance default (EN)', 'Défaut instance (EN)');
  return (
    <select
      className="language-select"
      aria-label={label}
      value={value ?? ''}
      disabled={disabled}
      onChange={change}
    >
      <option value="">{defaultLabel}</option>
      <LanguageOptions />
    </select>
  );
}

export function BrowserLanguageSelect({ defaultLanguage }: { defaultLanguage: Language }) {
  useLanguage();
  const preference = useBrowserLanguage();
  return (
    <LanguageSelect
      label={translate('Browser language', 'Langue du navigateur')}
      value={preference}
      defaultLanguage={defaultLanguage}
      onChange={setBrowserLanguage}
    />
  );
}
