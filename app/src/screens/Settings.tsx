import { type Key, LANGUAGES, type Language, useT } from '../i18n/index.ts'
import { type Settings as Values, settings, useSettings } from '../state/settings.ts'
import { Check, Choice, Field, PageHead, type ScreenProps } from '../ui/parts.tsx'

type Custom = keyof Values['custom']
const CUSTOM: { field: Custom; label: Key; min: number; max: number }[] = [
  { field: 'totalGb', label: 'settings.limits.total', min: 1, max: 10_000 },
  { field: 'entries', label: 'settings.limits.entries', min: 1, max: 10_000_000 },
  { field: 'ratio', label: 'settings.limits.ratio', min: 10, max: 100_000 },
  { field: 'seconds', label: 'settings.limits.seconds', min: 0, max: 86_400 },
]

export function Settings({ backend }: ScreenProps) {
  const t = useT()
  const now = useSettings()

  function setCustom(field: Custom, text: string, min: number, max: number) {
    const value = Math.round(Number(text))
    if (Number.isFinite(value) && value >= min && value <= max) settings.set({ custom: { ...now.custom, [field]: value } })
  }

  return (
    <>
      <PageHead title={t('settings.title')} />
      <div className="panel narrow">
        <Choice
          name="mode" legend={t('settings.mode')} value={now.expert ? 'expert' : 'simple'}
          onChange={(v) => settings.set({ expert: v === 'expert' })}
          options={(['simple', 'expert'] as const).map((m) => ({ value: m, label: t(`settings.mode.${m}`), text: t(`settings.mode.${m}.text`) }))}
        />
        <Field label={t('settings.language')}>
          <select value={now.language} onChange={(e) => settings.set({ language: e.target.value as Language })}>
            {Object.entries(LANGUAGES).map(([code, { label }]) => <option key={code} value={code} lang={code}>{label}</option>)}
          </select>
        </Field>
        {/* Dans un navigateur, le moteur applique ses propres plafonds, plus serrés. */}
        {backend.desktop && (
          <Field label={t('settings.limits')} hint={t('settings.limits.text')}>
            <select value={now.limits} onChange={(e) => settings.set({ limits: e.target.value as Values['limits'] })}>
              {(['standard', 'strict', 'custom'] as const).map((l) => <option key={l} value={l}>{t(`settings.limits.${l}`)}</option>)}
            </select>
          </Field>
        )}
        {backend.desktop && now.limits === 'custom' && (
          <div className="nested">
            {CUSTOM.map(({ field, label, min, max }) => (
              <Field key={field} label={t(label)}>
                <input type="number" min={min} max={max} defaultValue={now.custom[field]} onChange={(e) => setCustom(field, e.target.value, min, max)} />
              </Field>
            ))}
          </div>
        )}
        <Check checked={now.history} onChange={(history) => settings.set({ history })}>{t('settings.history')}</Check>
        <Check checked={now.reduceMotion} onChange={(reduceMotion) => settings.set({ reduceMotion })}>{t('settings.motion')}</Check>
      </div>
    </>
  )
}
