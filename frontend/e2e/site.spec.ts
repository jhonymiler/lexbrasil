import AxeBuilder from '@axe-core/playwright'
import { expect, type Page, test } from '@playwright/test'

// Toda resposta >= 400 durante a navegação é falha: sem backend, sem fallback que mascare 404 (Q15).
function trackFailures(page: Page): string[] {
  const failures: string[] = []
  page.on('response', (response) => {
    if (response.status() >= 400) failures.push(`${response.status()} ${response.url()}`)
  })
  page.on('pageerror', (error) => failures.push(`pageerror ${error.message}`))
  return failures
}

async function expectAccessible(page: Page) {
  const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze()
  expect(results.violations.map((violation) => `${violation.id}: ${violation.nodes.map((node) => node.target).join(' ')}`)).toEqual([])
}

async function expectNoHorizontalOverflow(page: Page) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)
  expect(overflow).toBeLessThanOrEqual(0)
}

/** AGENTS.md: a paleta não usa verde. Procura cor computada com o canal verde dominante. */
async function expectNoGreen(page: Page) {
  const greens = await page.evaluate(() => {
    const found = new Set<string>()
    for (const element of document.querySelectorAll('*')) {
      const style = getComputedStyle(element)
      for (const value of [style.color, style.backgroundColor, style.borderTopColor, style.fill, style.stroke]) {
        const [r, g, b] = (value.match(/[\d.]+/g) ?? []).map(Number)
        if (g !== undefined && g > r + 24 && g > b + 24) found.add(value)
      }
    }
    return [...found]
  })
  expect(greens).toEqual([])
}

test('home is the template portal, with the demo warning and real snapshot counts', async ({ page }) => {
  const failures = trackFailures(page)
  await page.goto('./')
  await expect(page.getByTestId('demo-banner')).toContainText('dados sintéticos')
  await expect(page.getByRole('heading', { level: 1, name: 'O Direito brasileiro, conectado.' })).toBeFocused()
  await expect(page.getByText(/3 normas federais vigentes catalogadas/)).toBeVisible()
  await expect(page.getByText(/^Q01 — /).first()).toBeVisible()
  await expectAccessible(page)
  await expectNoHorizontalOverflow(page)
  await expectNoGreen(page)
  expect(failures).toEqual([])
})

test('a verified finding opens the investigation station with states, evidence and the Lean proof', async ({ page }) => {
  const failures = trackFailures(page)
  await page.goto('./#/findings')
  await page.getByLabel('Estado lógico').selectOption('proof_verified')
  await expect(page).toHaveURL(/status=proof_verified/)
  await expect(page.getByRole('row')).toHaveCount(2)
  await page.getByRole('link', { name: /^Q01/ }).click()

  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Investigação de dispositivos legais')
  await expect(page.getByRole('heading', { level: 3, name: /^Q01/ })).toBeVisible()
  await expect(page.locator('#researchSummary')).toContainText('Prova Lean verificada')
  await expect(page.getByLabel('Código Lean (somente leitura)')).toContainText('theorem compliance_impossible')
  await page.getByRole('button', { name: /Trecho formalizado/ }).click()
  await expect(page.locator('#evidenceInspect')).toContainText('Por que importa')
  await expect(page.locator('#docCompare mark.evidence-mark').first()).toBeVisible()
  // Desmarcar uma premissa muda a leitura da conclusão, sem executar o solver.
  await page.locator('#assumptions input').first().uncheck()
  await expect(page.locator('#hypothesisResult')).not.toContainText('Prova Lean verificada')
  await expectAccessible(page)
  await expectNoHorizontalOverflow(page)

  await page.goBack()
  await expect(page).toHaveURL(/status=proof_verified/)
  expect(failures).toEqual([])
})

test('an unreviewed candidate is listed and opened with both provisions and its limitations (ADR-009)', async ({ page }) => {
  const failures = trackFailures(page)
  await page.goto('./#/findings')
  await expect(page.locator('main')).toContainText('não revisada(s) por pessoa')
  const row = page.getByRole('row').filter({ hasText: 'Par lexical a ler' }).first()
  await expect(row).toContainText('Não revisado')
  await row.getByRole('link').click()
  await expect(page.getByTestId('unreviewed')).toBeVisible()
  await expect(page.locator('#researchSummary')).toContainText('Possível divergência não revisada por pessoa')
  await expect(page.locator('#researchSummary')).toContainText('Sem representação formal')
  await expect(page.locator('#docCompare mark.evidence-mark').first()).toBeVisible()
  await expect(page.locator('#researchProof')).toContainText('não passou por solver nem por prova')
  // O visitante não conhece os documentos do repositório: nada de ADR, spec ou etapa interna no texto do site.
  await expect(page.locator('main')).not.toContainText(/ADR-\d|spec \d|passo \d/)
  await expectAccessible(page)
  await expectNoHorizontalOverflow(page)
  expect(failures).toEqual([])
})

test('deep links work on reload and provisions are reachable from search', async ({ page }) => {
  const failures = trackFailures(page)
  await page.goto('./#/search?q=relat%C3%B3rios')
  await page.reload()
  const hit = page.getByRole('listitem').filter({ hasText: 'disposições transitórias' }).first()
  await expect(hit.locator('mark').first()).toHaveText('relatórios')
  await hit.getByRole('link').click()
  await expect(page.locator('#lawReader h2')).toContainText('disposições transitórias')
  await expect(page.getByText('Os relatórios anteriores a esta norma permanecem válidos até sua substituição.')).toBeVisible()
  await page.getByRole('tab', { name: 'Histórico' }).click()
  await expect(page.getByRole('tabpanel')).toContainText('Nenhuma redação anterior')
  await expectAccessible(page)

  // Ctrl+K abre a busca do template; Enter leva à página de resultados.
  await page.keyboard.press('Control+k')
  await page.getByLabel('Buscar lei, artigo, conceito ou caso').fill('relatórios')
  await expect(page.locator('#searchResults button').first()).toBeVisible()
  await page.getByLabel('Buscar lei, artigo, conceito ou caso').press('Enter')
  await expect(page).toHaveURL(/#\/search\?q=/)

  await page.goto('./#/norms')
  await page.getByRole('button', { name: /^Norma Sintética nº 1, de 2 de janeiro de 2020/ }).click()
  await expect(page.locator('#lawReader h2')).toContainText('Norma Sintética nº 1')
  await expectAccessible(page)
  await expectNoHorizontalOverflow(page)
  expect(failures).toEqual([])
})

const screens = ['atlas', 'study', 'history', 'radar', 'overview', 'graph', 'investigation', 'formal', 'proofs', 'timeline', 'simulator', 'reports']

test('every template screen renders from the static snapshot and passes axe', async ({ page }) => {
  test.slow()
  const failures = trackFailures(page)
  for (const screen of screens) {
    await page.goto(`./#/${screen}`)
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
    await expect(page.getByRole('status').filter({ hasText: 'Carregando' })).toHaveCount(0)
    await expect(page.getByRole('alert')).toHaveCount(0)
    await expectAccessible(page)
    await expectNoHorizontalOverflow(page)
  }
  expect(failures).toEqual([])
})

test('the dashboard shows real indicators, a navigable graph and the case panel', async ({ page }) => {
  const failures = trackFailures(page)
  await page.goto('./#/overview')
  await expect(page.locator('.kpi')).toHaveCount(5)
  await expect(page.locator('.kpi').filter({ hasText: 'Provas verificadas (Lean)' })).toContainText('1')
  await expect(page.locator('#graph g.node').first()).toBeVisible()
  await expect(page.locator('#conflictPanel')).toContainText('Divergência')
  await page.getByRole('tab', { name: 'Contexto jurídico' }).click()
  await expect(page.locator('#caseBody')).toContainText('Não avaliado')
  await page.locator('.kpi').filter({ hasText: 'Possíveis divergências' }).click()
  await expect(page).toHaveURL(/#\/findings$/)
  await page.goto('./#/reports')
  await expect(page.getByText('HTTP 404')).toBeVisible()
  await expectNoGreen(page)
  expect(failures).toEqual([])
})

test('methodology and unknown routes render without a backend', async ({ page }) => {
  const failures = trackFailures(page)
  await page.goto('./#/methodology')
  await expect(page.getByText(/propext, Classical\.choice e Quot\.sound/)).toBeVisible()
  await expect(page.getByText('Triagem de possíveis divergências (sem IA)')).toBeVisible()
  await expect(page.getByText(/publicadas como não revisadas, junto com a contestação/)).toBeVisible()
  await expect(page.locator('main')).not.toContainText(/ADR-\d|spec \d|passo \d/)
  await expectAccessible(page)
  await page.goto('./#/nao-existe')
  await expect(page.getByRole('heading', { level: 1, name: 'Página não encontrada' })).toBeVisible()
  expect(failures).toEqual([])
})

test('the skip link moves focus to the content', async ({ page }) => {
  await page.goto('./')
  await expect(page.getByRole('heading', { level: 1 })).toBeFocused()
  const skip = page.getByRole('link', { name: 'Pular para o conteúdo' })
  await skip.focus()
  await expect(skip).toBeVisible()
  await page.keyboard.press('Enter')
  await expect(page.locator('#content')).toBeFocused()
})

test('a missing snapshot is an error with retry, not an empty site', async ({ page }) => {
  await page.route('**/data/manifest.json', (route) => route.fulfill({ status: 503, body: 'indisponível' }))
  await page.goto('./')
  await expect(page.getByRole('alert')).toContainText('Não foi possível carregar os dados do snapshot')
  await page.unroute('**/data/manifest.json')
  await page.getByRole('button', { name: 'Tentar novamente' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'O Direito brasileiro, conectado.' })).toBeVisible()
})
