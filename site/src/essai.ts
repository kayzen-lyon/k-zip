// Essai sans installation : le moteur Rust, compilé pour le navigateur, lit l'archive déposée.
import { Engine, EngineError, type Finding, type Inspection, type ScanReport, type Verdict } from '@kzip/moteur'
import { fr } from '../../app/src/i18n/fr.ts'
import { size } from '../../app/src/ui/format.ts'

const TONES: Record<Verdict, string> = { clean: 'bien', suspicious: 'alerte', malicious: 'danger', encrypted: 'calme', unavailable: 'calme', error: 'alerte' }
const SHOWN = 8

function node(tag: string, text = '', className = ''): HTMLElement {
  const element = document.createElement(tag)
  element.textContent = text
  element.className = className
  return element
}

function line(title: string, detail: string, side: string): HTMLElement {
  const item = node('li')
  const main = node('span')
  if (title) main.append(node('b', title))
  main.append(detail)
  item.append(main)
  if (side) item.append(node('span', side))
  return item
}

const label = (finding: Finding) => (fr as Record<string, string>)[`finding.${finding.code}`] ?? finding.code
const LEVELS = { danger: 'Danger', warning: 'Attention', info: 'À savoir' } as const

function showScan(host: HTMLElement, report: ScanReport): void {
  const badge = node('p', report.label, 'essai-verdict')
  badge.dataset.ton = TONES[report.verdict]
  const list = node('ul')
  report.findings.slice(0, SHOWN).forEach((f) => list.append(line(label(f), f.path ?? '', LEVELS[f.severity])))
  const none = report.findings.length === 0 ? [node('p', 'Aucun signe inhabituel dans la structure ni dans les noms.')] : [list]
  host.replaceChildren(badge, ...none)
}

function showFiles(host: HTMLElement, name: string, { summary, entries }: Inspection): void {
  const files = entries.filter((e) => e.kind !== 'directory')
  const list = node('ul')
  files.slice(0, SHOWN).forEach((e) => list.append(line('', e.path, size(e.size, 'fr'))))
  if (files.length > SHOWN) list.append(line('', `et ${files.length - SHOWN} autres`, ''))
  host.replaceChildren(
    node('h3', name),
    node('small', `${summary.label} · ${files.length} fichier${files.length > 1 ? 's' : ''} · ${size(summary.archiveBytes, 'fr')} compressés, ${size(summary.declaredBytes, 'fr')} une fois ouverts`),
    list,
  )
}

export function initEssai(root: HTMLElement): void {
  const find = <T extends HTMLElement>(name: string) => root.querySelector<T>(`[data-essai-${name}]`)
  const input = find<HTMLInputElement>('fichier')
  const status = find('etat')
  const result = find('resultat')
  const files = find('contenu')
  const verdict = find('analyse')
  if (!input || !status || !result || !files || !verdict) return
  const engine = new Engine()
  let current = 0

  const say = (text: string, error = false) => {
    status.textContent = text
    status.dataset.erreur = String(error)
  }

  async function open(name: string, blob: Blob): Promise<void> {
    const turn = ++current
    say('Lecture sur votre appareil…')
    try {
      const archive = await engine.open(name, blob)
      const inspection = await archive.inspect()
      const report = await archive.scan()
      await archive.close()
      if (turn !== current) return
      showFiles(files!, name, inspection)
      showScan(verdict!, report)
      result!.hidden = false
      say('Lu et analysé ici même. Rien n’a été envoyé.')
    } catch (cause) {
      if (turn !== current) return
      const error = EngineError.from(cause)
      result!.hidden = true
      say(error.code === 'password_required' ? 'Les noms de cette archive sont chiffrés. Ouvrez-la dans l’application, qui vous demandera le mot de passe.' : `Impossible de lire ce fichier : ${error.message}.`, true)
    }
  }

  root.addEventListener('dragover', (event) => { event.preventDefault(); root.classList.add('est-survole') })
  root.addEventListener('dragleave', () => root.classList.remove('est-survole'))
  root.addEventListener('drop', (event) => {
    event.preventDefault()
    root.classList.remove('est-survole')
    const file = event.dataTransfer?.files[0]
    if (file) void open(file.name, file)
  })
  find('choisir')?.addEventListener('click', () => input.click())
  input.addEventListener('change', () => {
    const file = input.files?.[0]
    if (file) void open(file.name, file)
    input.value = ''
  })
  find('piege')?.addEventListener('click', async () => {
    say('Chargement de l’exemple…')
    try {
      const response = await fetch('/exemple-piege.zip')
      if (!response.ok) throw new Error(String(response.status))
      await open('facture-urgente.zip', await response.blob())
    } catch {
      say('L’exemple n’a pas pu être chargé. Essayez avec un de vos fichiers.', true)
    }
  })
}
