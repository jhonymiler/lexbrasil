> **Situação no LexBrasil (10/12/2026).** Este texto foi incorporado pelo ADR-005 (aceito), pela spec 03 (seção Descoberta), pela spec 02, pelo PLAN (Fluxo) e pela tarefa T07. O quadro abaixo mostra o que foi adotado e o que ficou de fora. O texto original segue sem alterações.
>
> | Ideia | Situação |
> |---|---|
> | IA investiga, matemática valida (inverter a arquitetura) | Adotada. São quatro passos: candidatos sem LLM; investigador e contestador; formalização só do que sobreviver; Z3/Lean e revisão humana. |
> | Cruzamento direcionado em vez de todos contra todos | Adotada. Busca lexical (BM25) já em uso; detectores tipados (obrigação × proibição, prazos, competência) entregues no passo 1 (`scripts/analyze-federal`, T07). |
> | Embeddings e grafo de remissões para selecionar pares | Adiada. Entram como detectores quando houver medida de que acrescentam candidatos úteis. |
> | Amostragem exploratória | Adotada (`scripts/investigate --sample`). |
> | Agentes investigador e contestador | Adotados (`prompts/`). |
> | Agentes pesquisador e analista jurídico | Funções cobertas, por ora, pelas ferramentas de busca e pelo contestador (vigência, hierarquia, exceção). |
> | Agente formalizador | Pendente (passo 3, T06). |
> | Agente verificador | Z3 e Lean rodam por compilador determinístico a partir da IR, nunca como ferramenta chamada pelo LLM (spec 03). |
> | Ferramentas `search_legislation`, `get_article`, `get_article_history` | Adotadas como `search_legislation`, `read_provision` e `provision_history`. |
> | Ferramentas `check_validity`, `find_exceptions` e `get_related_articles` | Pendentes. |
> | Ferramenta `search_jurisprudence` | Pendente: não há fonte de jurisprudência coletada. |
> | Saída em JSON com trechos e offsets, conferida pelo backend | Adotada. O backend recalcula os offsets e descarta citação inexistente. |
> | Benchmark A–D com conflitos conhecidos | Adiado: não existe conjunto anotado com fonte, e ele não será inventado. |
> | Durable Workflows | Adiado (ADR-005, item 8): comando sequencial com cache por hash. |
> | `AiGateway` próprio em vez de port comunitário | Adotado. |
> | PostgreSQL + pgvector, Langfuse | Não adotados. SQLite até haver medição (PLAN); custo e transcrições ficam em `analysis_runs` e `storage/app/ai/`. |
> | "Começaria sem Lean" | Em parte. Lean não é aplicado ao corpus, só às hipóteses selecionadas, porque o FR06 exige prova verificada para `proof_verified`. |

Sim. Para o LexBrasil, acredito que **utilizar inteligência artificial diretamente na interpretação e no cruzamento dos textos seria mais eficiente para descobrir divergências do que tentar formalizar previamente toda a legislação brasileira em Lean**.

Mas eu não abandonaria a verificação formal. Mudaria sua posição dentro da arquitetura.

Em vez de transformar todas as leis em expressões matemáticas para depois procurar contradições, utilizaria a IA como investigadora e a matemática como mecanismo de validação das descobertas.

## **1. Comparação das abordagens**

| Capacidade                                | Análise lexical | IA semântica        | Lean / Z3                      |
| ----------------------------------------- | --------------- | ------------------- | ------------------------------ |
| Encontrar palavras semelhantes            | Excelente       | Excelente           | Não se aplica                  |
| Interpretar significado                   | Limitada        | Boa                 | Depende da formalização        |
| Compreender contexto jurídico             | Limitada        | Boa                 | Depende da formalização        |
| Identificar exceções implícitas           | Difícil         | Possível            | Exige modelagem                |
| Encontrar contradições indiretas          | Difícil         | Possível            | Excelente em modelos adequados |
| Descobrir ambiguidades                    | Limitada        | Boa                 | Difícil                        |
| Demonstrar uma contradição formalmente    | Não             | Sem garantia        | Excelente                      |
| Reproduzir conclusões deterministicamente | Sim             | Não necessariamente | Sim                            |
| Custo inicial de implementação            | Baixo           | Médio               | Alto                           |

O problema da formalização completa é que você precisaria construir uma representação matemática de conceitos jurídicos que nem sequer possuem interpretações consensuais entre juristas.

A IA consegue trabalhar com essa ambiguidade. O Lean exige que ela seja explicitamente modelada.

## **2. Eu inverteria a arquitetura do LexBrasil**

Arquitetura originalmente proposta

**Arquitetura proposta agora**

Dessa maneira, você não desperdiçaria recursos formalizando milhares de dispositivos que talvez não apresentem nenhuma divergência.

A formalização ocorreria quando houvesse algo relevante para demonstrar.

## **3. Como cruzar todos os textos sem gastar uma fortuna?**

Imagine um acervo hipotético de 100 mil dispositivos legais.

Quantidade de dispositivos legais

# **100.000**

Dispositivos relacionados por unidade

**30**

Cruzamento de todos contra todos

# **4.999.950.000**

Cruzamento direcionado por relevância

# **3.000.000**

## **Até 99.94% menos comparações**

Estimativa ilustrativa antes da deduplicação. A redução de comparações não garante a mesma cobertura de descobertas.

Eu utilizaria múltiplos mecanismos para selecionar os textos que devem ser cruzados:

- **Embeddings:** encontrar dispositivos semanticamente relacionados.
- **Busca lexical:** encontrar termos jurídicos específicos e referências explícitas.
- **Grafo:** identificar dependências diretas e indiretas.
- **IA:** gerar novas hipóteses de investigação e buscar dispositivos que possam confirmá-las ou refutá-las.
- **Amostragem exploratória:** investigar relações fora dos agrupamentos conhecidos.

Não dependeria exclusivamente dos embeddings, pois textos que se contradizem podem utilizar vocabulários completamente diferentes.

## **4. Criaria uma equipe de agentes investigadores**

Aqui entra uma abordagem multiagente que considero particularmente adequada ao projeto.

| Agente            | Responsabilidade                                              |
| ----------------- | ------------------------------------------------------------- |
| Investigador      | Encontrar possíveis divergências entre dispositivos.          |
| Pesquisador       | Buscar outras leis, exceções, definições e jurisprudência.    |
| Contestador       | Encontrar qualquer argumento capaz de invalidar a descoberta. |
| Analista jurídico | Examinar vigência, hierarquia, competência e aplicabilidade.  |
| Formalizador      | Converter o problema específico em linguagem lógica.          |
| Verificador       | Executar ferramentas determinísticas para validar as provas.  |

O agente contestador seria especialmente importante. Seu objetivo não seria concordar com a descoberta, mas destruí-la.

A concordância entre agentes, entretanto, não constitui prova: modelos diferentes podem compartilhar os mesmos erros.

## **5. Pesquisas recentes apontam nessa direção**

Encontrei trabalhos científicos bastante relacionados à proposta:

| Pesquisa                                                                                                                                                            | Contribuição                                                                     |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| [Clash-of-Leges](https://doi.org/10.1016/j.eswa.2025.130182?utm_source=chatgpt.com)                                                                                 | Dataset específico para detectar, explicar e fundamentar conflitos legislativos. |
| [LegalWiz](https://www.centific.com/publications/legalwiz-a-multi-agent-generation-framework-for-contradiction-detection-in-legal-documents?utm_source=chatgpt.com) | Arquitetura multiagente para identificação de contradições jurídicas.            |
| [LCR-CN](https://www.nature.com/articles/s41597-026-07195-2?utm_source=chatgpt.com)                                                                                 | Investigação automatizada de conflitos na legislação chinesa.                    |
| [Proof-Carrying Neuro-Symbolic Reasoning](https://www.mdpi.com/2504-2289/10/9/295?utm_source=chatgpt.com)                                                           | Integração de LLMs com raciocínio simbólico e evidências verificáveis.           |
| [LegalBench](https://hazyresearch.stanford.edu/legalbench/?utm_source=chatgpt.com)                                                                                  | Benchmark para avaliar a capacidade de raciocínio jurídico das IAs.              |

Uma revisão científica publicada em 2026 também aponta arquiteturas híbridas, combinando recuperação semântica, inferência textual, grafos de conhecimento e regras jurídicas, como uma direção promissora. Isso não significa que sua superioridade esteja demonstrada para toda a legislação brasileira.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://www.mdpi.com\&sz=32)

MDPI+4



## **6. Como eu validaria a estratégia antes de construir tudo**

Criaria um benchmark brasileiro próprio, contendo conflitos já identificados judicialmente, conflitos aparentes resolvidos por exceções, normas compatíveis e contradições artificiais controladas.

Executaria quatro versões do motor sobre o mesmo conjunto:

| Experimento | Estratégia                             |
| ----------- | -------------------------------------- |
| A           | Análise lexical tradicional            |
| B           | Embeddings + LLM                       |
| C           | Embeddings + grafo + múltiplos agentes |
| D           | Multiagentes + verificação formal      |

Mediria precisão, capacidade de recuperação dos conflitos conhecidos, falsos positivos, custo por descoberta válida e tempo de processamento.

Assim, poderíamos decidir cientificamente se o Lean está realmente agregando valor suficiente para justificar sua complexidade.

## **7. A stack poderia ficar muito mais simples**

| Tecnologia                 | Responsabilidade                                             |
| -------------------------- | ------------------------------------------------------------ |
| Laravel Rust               | Orquestração, filas, agendamento e API.                      |
| PostgreSQL + pgvector      | Legislação, embeddings e relações.                           |
| LLM econômico              | Triagem de potenciais conflitos.                             |
| LLM de raciocínio avançado | Investigação aprofundada.                                    |
| Z3                         | Verificação de restrições lógicas.                           |
| Lean 4                     | Demonstrações formais selecionadas.                          |
| Langfuse                   | Observabilidade, custos e rastreabilidade das investigações. |

Inclusive, o grafo legislativo poderia ser enriquecido progressivamente pelas próprias investigações, em vez de exigir uma ontologia completa antes de começar.

**Eu começaria o LexBrasil sem Lean.** Primeiro desenvolveria um excelente motor de investigação semântica, mediria sua capacidade de identificar divergências reais e, posteriormente, incorporaria a verificação formal onde ela efetivamente contribuísse.

Para um projeto de utilidade pública, o mais importante é que cada descoberta seja acompanhada de evidências transparentes, interpretações explícitas e fontes verificáveis — e não que necessariamente seja expressa como um teorema matemático.

![alt text](image.png) 

![alt text](image-1.png)
![alt text](image-2.png)

![alt text](image-3.png)

![alt text](image-4.png)

![alt text](image-5.png) 

![alt text](image-6.png) 

No Laravel Rust, eu separaria a **infraestrutura de execução dos agentes** da **inteligência dos agentes**.

Pesquisei o ecossistema atual do framework e encontrei três possibilidades, incluindo uma biblioteca que surgiu especificamente para portar o Laravel AI SDK para Rust.

## **1. O que já existe no Laravel Rust?**

| Recurso                  | Disponibilidade                    |
| ------------------------ | ---------------------------------- |
| Jobs e filas             | Nativo                             |
| Encadeamento de jobs     | Nativo                             |
| Processamento em batches | Nativo                             |
| Durable Workflows        | Nativo                             |
| Agendamento de tarefas   | Nativo                             |
| Injeção de dependências  | Nativo                             |
| Laravel AI SDK oficial   | Documentado para PHP               |
| Agent Kit oficial        | Disponível para PHP                |
| SDK de IA para Rust      | Existem alternativas da comunidade |

O Laravel Rust já possui grande parte da infraestrutura necessária para orquestrar agentes, especialmente com seus **Durable Workflows**, que permitem coordenar processos de longa duração.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://laravel.com\&sz=32)

Laravel Blog+2



Não encontrei, até o momento, uma versão oficial do Laravel AI SDK para Rust. Entretanto, existe um port comunitário chamado `laravel-ai`, que oferece agentes, ferramentas, embeddings, conversações e integração MCP.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://artisancrates.dev\&sz=32)

Artisan Crates



## **2. Bibliotecas que você pode utilizar**

| Biblioteca                | Finalidade                                                  | Repositório                                                                         |
| ------------------------- | ----------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| **Laravel AI (Rust)**     | Port comunitário do Laravel AI SDK.                         | [GitHub](https://github.com/rivervo/laravel-ai?utm_source=chatgpt.com)              |
| **Rig**                   | Framework Rust especializado em agentes, ferramentas e RAG. | [Documentação](https://rig.rs/?utm_source=chatgpt.com)                              |
| **Laravel AI SDK (Rust)** | Outro port comunitário do SDK oficial.                      | [Docs.rs](https://docs.rs/laravel-ai-sdk/latest/ai/?utm_source=chatgpt.com)         |
| **GenAI Agents**          | Framework de agentes com suporte a diferentes provedores.   | [Docs.rs](https://docs.rs/genai-agents/latest/genai_agents/?utm_source=chatgpt.com) |

Para o LexBrasil, avaliaria principalmente o **Rig** e o **Laravel AI (Rust)**.

O primeiro é independente do Laravel e possui abstrações próprias para agentes, ferramentas, memória e recuperação de documentos. O segundo procura preservar a experiência de desenvolvimento do Laravel AI SDK em PHP.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://rig.rs\&sz=32)

Rig+1



## **3. Como seria criar um agente em Laravel Rust?**

Utilizando o port comunitário `laravel-ai`, você instalaria:

```
cargo add laravel-ai
```

Registraria o service provider no `src/app.rs`:

```
use laravel_ai::AiServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(AiServiceProvider);
    })
```

Configuraria os provedores no `.env`:

```
OPENAI_API_KEY=
ANTHROPIC_API_KEY=
GEMINI_API_KEY=
```

A partir disso, criar um agente é relativamente simples.

### **Agente investigador**

```
use laravel_ai::Agent;

pub struct Investigator;

impl Agent for Investigator {
    fn instructions(&self) -> String {
        r#"
        Você é um investigador de conflitos
        normativos da legislação brasileira.

        Identifique incompatibilidades entre
        obrigações, proibições e permissões.

        Considere:
        - Vigência das normas
        - Sujeitos envolvidos
        - Exceções
        - Hierarquia normativa
        - Condições de aplicabilidade

        Cite literalmente os trechos relevantes.
        Não invente dispositivos legais.
        Não presuma que todo conflito seja
        uma inconstitucionalidade.
        "#.into()
    }
}
```

Executando o agente:

```
let response = Investigator
    .prompt("Analise os seguintes dispositivos...")
    .await?;

println!("{}", response.text);
```

Essa estrutura segue a API documentada pelo projeto comunitário.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://github.com\&sz=32)

GitHub



## **4. Mas o que torna isso realmente um agente?**

A diferença entre simplesmente chamar uma IA e construir um agente está principalmente na capacidade de utilizar ferramentas para investigar autonomamente.

Você disponibilizaria funções Rust que a IA poderia chamar durante uma investigação.

| Ferramenta             | Responsabilidade                                |
| ---------------------- | ----------------------------------------------- |
| `search_legislation`   | Pesquisa semântica e textual.                   |
| `get_article`          | Recupera o texto original de um artigo.         |
| `get_related_articles` | Consulta relações no grafo legislativo.         |
| `get_article_history`  | Recupera redações anteriores.                   |
| `check_validity`       | Verifica vigência registrada na base.           |
| `find_exceptions`      | Busca dispositivos potencialmente excepcionais. |
| `search_jurisprudence` | Pesquisa decisões judiciais relevantes.         |
| `verify_z3`            | Executa verificações de restrições.             |
| `verify_lean`          | Executa demonstrações formais.                  |

A IA poderia decidir quais ferramentas utilizar e em qual sequência, dentro de limites determinados pela aplicação.

## **5. Como orquestrar os agentes?**

Aqui está o recurso do Laravel Rust que considero mais interessante para seu projeto: **Durable Workflows**.

Você não precisaria necessariamente de CrewAI, LangGraph ou de um serviço Python separado para coordenar os agentes.

O Laravel Rust já oferece um mecanismo de workflows persistentes, executados sobre seus workers de filas, com armazenamento dos resultados intermediários e retomada de execução.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://laravel.com\&sz=32)

Laravel Blog+1



Cada etapa possui seu próprio resultado persistido, orçamento e política de reexecução.

Conceitualmente, o workflow ficaria assim:

```
use laravel::workflow::{Run, workflow};

#[workflow]
impl LegalInvestigation {
    async fn handle(
        self,
        run: &Run
    ) -> laravel::Result<()> {

        let candidate = run.step(
            "investigate",
            self.investigate()
        ).await?;

        let evidence = run.step(
            "research",
            self.research(&candidate)
        ).await?;

        let objections = run.step(
            "challenge",
            self.challenge(&evidence)
        ).await?;

        let conclusion = run.step(
            "evaluate",
            self.evaluate(&evidence, &objections)
        ).await?;

        run.step(
            "persist",
            self.persist(&conclusion)
        ).await?;

        Ok(())
    }
}
```

A sintaxe de `#[workflow]` e `run.step()` pertence à API real do Laravel Rust. Os métodos de investigação acima seriam implementações próprias do LexBrasil; o exemplo é arquitetural e não foi compilado.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://laravel.com\&sz=32)

Laravel Rust+1



## **6. Estrutura de diretórios**

Eu organizaria o projeto desta forma:

```
lexbrasil/
├── src/
│   ├── agents/
│   │   ├── investigator.rs
│   │   ├── researcher.rs
│   │   ├── challenger.rs
│   │   ├── legal_analyst.rs
│   │   └── formalizer.rs
│   │
│   ├── workflows/
│   │   ├── legal_investigation.rs
│   │   └── corpus_analysis.rs
│   │
│   ├── tools/
│   │   ├── legislation_search.rs
│   │   ├── article_reader.rs
│   │   ├── graph_explorer.rs
│   │   ├── jurisprudence.rs
│   │   ├── lean_verifier.rs
│   │   └── z3_verifier.rs
│   │
│   ├── services/
│   │   ├── ai_gateway.rs
│   │   ├── embeddings.rs
│   │   ├── legislation.rs
│   │   └── evidence_validator.rs
│   │
│   ├── models/
│   ├── jobs/
│   └── controllers/
│
├── prompts/
│   ├── investigator.md
│   ├── researcher.md
│   ├── challenger.md
│   └── legal_analyst.md
│
├── evaluations/
│   ├── known_conflicts.json
│   └── false_positives.json
│
└── Cargo.toml
```

Manter os prompts em arquivos Markdown separados permitiria versionar e avaliar alterações no comportamento dos agentes sem misturá-las com a lógica da aplicação.

## **7. Os agentes deveriam retornar dados, não apenas textos**

Essa decisão é fundamental para alimentar todos aqueles recursos gráficos do painel que construímos.

Um agente investigador deveria retornar algo semelhante a:

```
{
  "classification": "potential_conflict",
  "type": "obligation_prohibition",
  "articles": [
    {
      "id": "norm_a",
      "excerpt": "É obrigatório realizar X",
      "start_offset": 120,
      "end_offset": 144
    },
    {
      "id": "norm_b",
      "excerpt": "É proibido realizar X",
      "start_offset": 85,
      "end_offset": 106
    }
  ],
  "conditions": [],
  "exceptions": [],
  "logical_dependencies": [],
  "requires_human_review": true
}
```

Isso permitiria gerar automaticamente:

- Destaques dos textos legais lado a lado.
- Grafos de dependências.
- Caminhos de raciocínio.
- Mapas de calor.
- Relatórios de divergências.
- Indicadores de cobertura.
- Histórico das investigações.

O backend ainda precisaria verificar se as citações e suas posições realmente correspondem aos textos originais.

## **8. Comparando com CrewAI e LangGraph**

| Recurso                  | Laravel Rust + SDK de IA             | CrewAI                 | LangGraph              |
| ------------------------ | ------------------------------------ | ---------------------- | ---------------------- |
| Definição de agentes     | SDK externo                          | Nativo                 | Integrável             |
| Ferramentas              | SDK externo                          | Nativo                 | Nativo                 |
| Orquestração             | Durable Workflows                    | Crews e Flows          | Grafos de estado       |
| Persistência de execução | Nativo                               | Disponível             | Disponível             |
| Filas                    | Nativo                               | Depende da arquitetura | Depende da arquitetura |
| Agendamento              | Nativo                               | Depende da arquitetura | Depende da arquitetura |
| API web                  | Nativo                               | Externo                | Externo                |
| Tipagem                  | Rust                                 | Python                 | Python                 |
| Observabilidade          | OpenTelemetry + instrumentação de IA | Integrações            | Integrações            |

O Laravel Rust também possui instrumentação OpenTelemetry integrada para diversas operações do framework. Você poderia complementar isso com Langfuse para acompanhar tokens, custos, resultados e qualidade das investigações.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://laravel.com\&sz=32)

Laravel Blog



## **9. Minha recomendação para o LexBrasil**

Eu construiria inicialmente um **monólito modular em Laravel Rust**, utilizando:

- **Durable Workflows** para coordenar as investigações.
- **Rig ou Laravel AI comunitário** para implementar os agentes.
- **PostgreSQL + pgvector** para o conhecimento legislativo.
- **Langfuse** para observabilidade das IAs.
- **Lean e Z3** posteriormente, como ferramentas especializadas.

Como os ports do Laravel AI são muito recentes, criaria uma abstração própria chamada `AiGateway`, evitando que todo o projeto fique acoplado a uma biblioteca ainda pouco madura.

O backend de investigação poderia rodar inclusive no seu servidor Ubuntu, enquanto o portal público continuaria hospedado gratuitamente no GitHub Pages. As investigações seriam processadas independentemente da navegação dos usuários, publicando os resultados validados como dados estáticos.

**Não vejo necessidade de introduzir Python ou CrewAI neste momento.** O mecanismo nativo de workflows do Laravel Rust, combinado com uma biblioteca de IA, já oferece uma base bastante interessante para construir seu próprio sistema multiagente.