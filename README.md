<div align="center">

# LexBrasil — Inteligência Legislativa

**Legislação federal brasileira vigente, artigo por artigo, com fonte oficial, histórico de redações e busca.**<br>
**E um observatório de possíveis divergências entre normas, sempre com método e limitações à vista.**

### [Acessar o site: lexbrasil-six.vercel.app →](https://lexbrasil-six.vercel.app)

[![Site](https://img.shields.io/badge/site-lexbrasil--six.vercel.app-344ba7)](https://lexbrasil-six.vercel.app)
[![Testes](https://github.com/jhonymiler/lexbrasil/actions/workflows/test.yml/badge.svg)](https://github.com/jhonymiler/lexbrasil/actions/workflows/test.yml)
![Rust](https://img.shields.io/badge/Rust-1.100.1-171e32)
![Laravel Rust](https://img.shields.io/badge/Laravel_Rust-0.3.0-171e32)
![Lean](https://img.shields.io/badge/Lean-4.36.0-171e32)
![Z3](https://img.shields.io/badge/Z3-4.16.0-171e32)
![Node](https://img.shields.io/badge/Node-22-171e32)
![Dados](https://img.shields.io/badge/dados-CC_BY_4.0-6556cf)

[Abrir o site](https://lexbrasil-six.vercel.app) · [Como usar](#como-usar-o-site) · [Rodar localmente](#rodar-localmente) · [Como funciona](#como-funciona) · [Metodologia](https://lexbrasil-six.vercel.app/#/methodology)

</div>

[![Painel de auditoria do LexBrasil: indicadores do acervo, grafo das normas e das alterações entre elas, e uma possível divergência entre os artigos 102 e 105 da Constituição](docs/images/painel.png)](https://lexbrasil-six.vercel.app/#/overview)

> [!IMPORTANT]
> O LexBrasil não é parecer jurídico. As possíveis divergências publicadas **ainda não foram revisadas por pessoa**: cada uma aparece marcada como “Não revisado”, com o método que a encontrou e as suas limitações. Nenhuma delas é conclusão de conflito, ilegalidade ou inconstitucionalidade.

## O que tem no site

| | |
|---|---|
| **Biblioteca legislativa**<br>Texto vigente de cada norma, por dispositivo, com o histórico de redações, quem alterou cada artigo, notas da fonte e link para o texto oficial. | ![Leitor da Biblioteca com o texto do Decreto-Lei 891/1938](docs/images/biblioteca.png) |
| **Pesquisa**<br>Busca por norma, número, assunto ou trecho de artigo, calculada no próprio navegador. Atalho <kbd>Ctrl</kbd> + <kbd>K</kbd>. | ![Resultados da pesquisa por “consumidor”](docs/images/pesquisa.png) |
| **Início**<br>Busca, normas em destaque, alterações recentes e as possíveis divergências publicadas. | ![Página inicial do LexBrasil](docs/images/inicio.png) |
| **Possíveis divergências**<br>Os dois dispositivos lado a lado, com o trecho marcado, o método, a contestação (quando a hipótese veio de IA) e o estado de revisão. | ![Investigação de uma possível divergência entre dois artigos da Constituição](docs/images/divergencia.png) |

Também há o **Atlas do Direito** (as normas e as alterações de texto que uma fez na outra), **Estudos** (cartões de revisão montados do texto oficial), **História legislativa**, **Radar** das alterações recentes e **Relatórios** com os dados do snapshot para baixar.

<details>
<summary><b>No celular</b></summary>

<img src="docs/images/celular.png" alt="Biblioteca legislativa do LexBrasil no celular, com a lista de normas e o número de possíveis divergências de cada uma" width="320">

</details>

## O acervo neste momento

Snapshot `prod-a6d6badc99c3a7f0`, referência 11/12/2026[^snapshot]:

| | |
|---|---:|
| Normas federais vigentes catalogadas | 35.823 |
| …com texto estruturado por dispositivo | 5.264 |
| Dispositivos vigentes | 282.108 |
| Redações registradas (incluindo as anteriores) | 291.829 |
| Possíveis divergências publicadas | 350 |
| …revisadas por pessoa | 0 |
| Regras formalizadas e provas Lean verificadas | 0 |

> [!NOTE]
> Apenas normas **vigentes** entram no acervo: 1.296 normas marcadas na fonte como fora de vigência ficam de fora. Normas que a fonte publica só com metadados aparecem com ementa e classificação, e o leitor indica que falta o texto.

## Como usar o site

- [x] **Achar uma lei:** digite o número (“8.078”), o apelido (“Código de Defesa do Consumidor”) ou um assunto na busca do topo, ou use <kbd>Ctrl</kbd> + <kbd>K</kbd>.
- [x] **Ler um artigo:** na Biblioteca, escolha a norma e clique no artigo. O painel ao lado mostra as redações anteriores, a norma que alterou e o link para o texto oficial no normas.leg.br.
- [x] **Ver o que mudou:** “Evolução do texto” e “Radar legislativo” listam as alterações mais recentes; cada linha abre o histórico do dispositivo.
- [x] **Examinar uma possível divergência:** em “Divergências”, abra um caso. Os dois textos ficam lado a lado com o trecho marcado; o ícone de documento abre o artigo na Biblioteca.
- [x] **Baixar os dados:** “Relatórios” exporta casos, grafo, estatísticas e o manifesto. Todo arquivo do snapshot tem hash SHA-256 no inventário.
- [ ] **Revisar uma divergência:** ainda não há fluxo de revisão no site; está no planejamento.

Cada norma também tem uma página própria e indexável, em `/normas/<tipo>-<número>-<ano>/` (por exemplo, [`/normas/decreto-lei-891-1938/`](https://lexbrasil-six.vercel.app/normas/decreto-lei-891-1938/)).

## Como funciona

```mermaid
flowchart LR
    subgraph Fontes oficiais
        S[Senado Federal<br>Dados Abertos]
        N[normas.leg.br<br>LexML]
    end
    S -- inventário --> C
    N -- texto por dispositivo --> C
    S -- compilação vigente --> C
    C[Coleta<br>Rust] --> DB[(SQLite<br>fonte + hash)]
    DB --> T[Triagem<br>sem IA]
    DB --> IA[Investigação por IA<br>com contestador]
    DB --> F[Formalização<br>IR validada]
    F --> Z[Z3]
    Z --> L[Lean 4]
    T & IA & L --> E[Export<br>snapshot com hash]
    E --> W[Site estático<br>React + Vite]
```

1. **Coleta.** O inventário vem dos Dados Abertos do Senado; o texto por dispositivo, do normas.leg.br. Quando a fonte só publica metadados, o texto vem da compilação vigente que o Senado disponibiliza. Cada captura guarda URL, data e hash.
2. **Triagem de possíveis divergências, sem IA.** Cada dispositivo é dividido em orações classificadas por palavras de obrigação, permissão, proibição, prazo ou competência. Três buscas comparam orações de vocabulário parecido pelo cosseno TF-IDF: obrigação ou permissão contra proibição, prazos diferentes na mesma unidade e competência exclusiva atribuída a órgãos diferentes.
3. **Investigação por IA.** Um agente levanta hipóteses e outro as contesta. Só leem dispositivos vigentes, e cada trecho citado é conferido no texto armazenado.
4. **Formalização e prova.** Dispositivos viram regras numa representação intermediária validada; o Z3 procura uma forma de cumprir todas ao mesmo tempo e, quando não existe, o Lean 4 verifica a prova gerada da própria representação, nunca de texto escrito por modelo.
5. **Publicação.** Um snapshot estático e versionado, com o hash de cada arquivo, é o que o site lê. Não há servidor, banco nem chave de API em produção.

<details>
<summary><b>Como a busca ordena os resultados</b></summary>

A busca roda no navegador e combina duas listas: BM25F, com peso por campo, sobre normas e dispositivos, e trigramas sobre os nomes das normas. As listas são fundidas por _Reciprocal Rank Fusion_:

$$\mathrm{RRF}(d) = \sum_{r \in \text{listas}} \frac{1}{k + \mathrm{pos}_r(d)}, \qquad k = 60$$

</details>

## Rodar localmente

> [!TIP]
> Para só ver o site com dados sintéticos, bastam Node 22 e `npm`: `cd frontend && npm ci && npm run dev`.

O pipeline completo usa as versões fixadas no repositório:

| Ferramenta | Versão | Onde está fixada |
|---|---|---|
| Rust | 1.100.1 | `rust-toolchain.toml` |
| Laravel Rust | 0.3.0 | `Cargo.toml` |
| Lean 4 (via elan) | 4.36.0 | `proofs/lean-toolchain` |
| Z3 | 4.16.0 | `scripts/env` |
| Node | 22.16.0 | `.nvmrc` |

```sh
scripts/bootstrap            # confere as versões, cria o .env, migra o SQLite e instala o frontend
scripts/demo                 # coleta, formaliza, analisa (Z3), prova (Lean) e exporta o snapshot de demonstração
scripts/test                 # Rust, contratos, frontend e testes de ponta a ponta em / e em /lexbrasil/
scripts/build-site --demo    # site estático em frontend/dist, sem API nem chave
```

<details>
<summary><b>Acervo federal real (horas de coleta, banco local próprio)</b></summary>

```sh
scripts/collect-federal              # inventário do Senado e textos de normas.leg.br (pausa de 1,2 s por requisição)
scripts/collect-federal --compiled   # compilações do Senado para normas sem texto estruturado
scripts/analyze-federal              # triagem de possíveis divergências, sem IA
DATABASE_URL="sqlite://storage/app/lexbrasil-federal.sqlite?mode=rwc" scripts/export --mode production --prune
scripts/build-site                   # build de produção a partir de frontend/public/data
```

O banco federal e as capturas brutas ficam em `storage/app/`, fora do Git. O snapshot exportado em `frontend/public/data` é o que vai para o repositório e para o site.

</details>

## Publicação

A Vercel publica a partir da pasta `frontend` (configuração em [`frontend/vercel.json`](frontend/vercel.json)); o GitHub Pages tem um workflow manual em [`.github/workflows/pages.yml`](.github/workflows/pages.yml). As variáveis abaixo são opcionais:

| Variável | Para quê |
|---|---|
| `SITE_URL` | Endereço público do site (ex.: `https://lexbrasil-six.vercel.app`). Ativa canonical, Open Graph absoluto e `sitemap.xml`. |
| `VITE_GA_ID` | ID do Google Analytics 4 (`G-…`) ou de um contêiner do Tag Manager (`GTM-…`). Sem ele, nada do Google é carregado; com ele, a tag só entra depois que o visitante aceita. Com contêiner, cada tela vira o evento `lexbrasil_page_view` no `dataLayer`, com `page_location` e `page_title`. As páginas de norma carregam a tag só para quem já aceitou. |
| `GOOGLE_SITE_VERIFICATION` | Código da meta de verificação do Google Search Console. |
| `BASE_PATH` | Prefixo do site quando ele não fica na raiz (ex.: `/lexbrasil/` no GitHub Pages). |

> [!WARNING]
> A branch `main` é protegida: mudanças entram só por pull request, inclusive as do dono do repositório. Cada merge na `main` publica o site na Vercel.

## Estrutura do repositório

<details>
<summary>Ver pastas</summary>

```text
src/            aplicação Laravel Rust: comandos do pipeline (src/console), ações, serviços e HTTP local opcional
crates/         núcleo em Rust puro: domain, ingest (leitores das fontes), analysis (triagem, SMT, Lean) e export
database/       migrations do SQLite
frontend/       site estático (React, TypeScript e Vite), dados do snapshot em public/data e demonstração em demo/data
contracts/      JSON Schemas do manifesto, do inventário, da IR e do dossiê de cada divergência
proofs/         toolchain Lean fixada; as provas geradas ficam em storage/
fixtures/       normas sintéticas de teste, nunca publicadas como produção
docs/           constituição do projeto, especificações, decisões (ADRs) e diário de implementação
scripts/        comandos estáveis do projeto (bootstrap, demo, test, export, build-site…)
```

</details>

O projeto segue desenvolvimento guiado por especificação: [`docs/CONSTITUTION.md`](docs/CONSTITUTION.md) traz os invariantes, [`docs/SPEC.md`](docs/SPEC.md) e [`docs/specs/`](docs/specs) os contratos e critérios de aceite, e [`docs/implementation-log.md`](docs/implementation-log.md) registra cada entrega com os comandos e resultados. Instruções para agentes de código estão em [`AGENTS.md`](AGENTS.md).

## Limitações conhecidas

> [!CAUTION]
> - Nenhuma das 350 possíveis divergências foi lida por pessoa; duas das três hipóteses levantadas por IA foram derrubadas pelo próprio contestador e aparecem no fim da lista.
> - Ainda não há regras formalizadas do acervo real, então nenhuma prova Lean sobre legislação real.
> - A compilação vigente do Senado não informa desde quando cada redação vale e não substitui o Diário Oficial.
> - A lista de normas usada pela Biblioteca e pela busca é baixada inteira (cerca de 5 MB comprimidos) na primeira visita a essas telas; os dispositivos são buscados por partes.

## Dados e licenças

Textos e metadados do normas.leg.br são publicados sob [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), atribuídos ao Congresso Nacional. O inventário vem dos [Dados Abertos do Senado Federal](https://www12.senado.leg.br/dados-abertos), de uso livre com citação da fonte. A licença do código deste repositório ainda não foi definida; a do esqueleto oficial do Laravel Rust, de onde partiu a aplicação, está em [`docs/licenses/`](docs/licenses).

[^snapshot]: Os números mudam a cada snapshot publicado; os do site são sempre os do manifesto em `frontend/public/data/manifest.json`.
