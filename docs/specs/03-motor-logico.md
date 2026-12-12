# 03 — Motor lógico, SMT e Lean (FR05–FR07, FR10)

## Semântica inicial: cumprimento simultâneo, não verdade da lei
Contexto c contém sujeito, ação, objeto, jurisdição, tempo e demais atributos. Uma regra está ativa quando seu escopo e intervalo coincidem, suas condições são satisfeitas e nenhuma exceção modelada se aplica. Separar condições factuais de escolhas de cumprimento. Para cada evento atômico use variável booleana `done(c, action)`; obrigação ativa impõe `done`; proibição ativa impõe `not done`. Regras constitutivas podem estabelecer implicações sobre fatos ou consequências, explicitamente tipadas. Permissão fraca não impõe `done` e não implica conflito automático com proibição; direito/permissão forte exige semântica adicional e pode ser registrado como tensão até implementação. Não derivar fatos do mundo a partir de obrigação.

Investigar um contexto factualmente possível sem imposições normativas (SAT ou testemunha revisada), depois testar cumprimento de todas as obrigações no mesmo contexto. Dado um contexto, UNSAT do cumprimento significa incompatibilidade condicional. Não declarar conflito se as próprias condições factuais forem impossíveis; contexto desconhecido fica indeterminado. Para procurar contextos de conflito no fragmento finito, enumerar partições de condições/tempo ou usar estratégia de solver com busca de testemunha e nova checagem de cumprimento; uma única consulta SAT global não prova ausência de conflito. Relatar domínio, limites, cobertura de enumeração e alternativas interpretativas. Obrigações subsidiárias, exceções, permissões fortes, ponderação de princípios e lógica defeasible completa ficam fora do fragmento inicial; registrar explicitamente.

## Descoberta
O cruzamento segue o ADR-005 (origem: `docs/Ideia.md`): a IA investiga e a verificação formal valida as descobertas selecionadas. Não se formaliza o corpus inteiro antes de saber onde procurar. Há quatro passos, e cada um só recebe o que sobrou do anterior.

1. **Candidatos sem LLM.** Detectores determinísticos varrem todos os dispositivos vigentes do escopo e geram pares tipados.
   - `direct`: obrigação ou permissão em um dispositivo e proibição em outro.
   - `numeric`: prazos diferentes na mesma unidade.
   - `competence`: a mesma matéria atribuída a órgãos diferentes.

   A modalidade de um dispositivo enumerado vem do cabeçalho que o introduz (por exemplo, "É vedado à União:" vale para os incisos). Itens com várias matérias separadas por ";" são comparados oração por oração. Ficam fora:
   - pares do mesmo artigo;
   - textos de alteração e todo o subárvore do artigo alterador, que reproduzem a redação de outra norma;
   - cópias de texto entre normas (fica a da norma mais antiga);
   - leis orçamentárias anuais (LDO, LOA, PPA), que valem só para o seu exercício;
   - em pares diretos, orações que ordenam ou permitem e também proíbem, porque já trazem a própria exceção;
   - em prazos, orações que contêm também o valor da outra;
   - pares de normas diferentes em que as duas orações falam de "esta Lei" (ou "sua competência", nas competências);
   - em competências, pares sem competência exclusiva ("privativamente", "exclusivamente", "originariamente") e atribuições que se repetem quase iguais sob três ou mais órgãos;
   - orações com menos de 4 termos de conteúdo.

   Limites de diversidade: um dispositivo entra em no máximo 3 pares por tipo, e um par de normas em no máximo 3.

   A nota de cada par é a similaridade TF-IDF por cosseno entre as orações, com IDF do corpus. Cada candidato guarda:
   - método e versão do detector;
   - trechos com offsets em caracteres e cabeçalho usado;
   - nota.

   O candidato nasce `candidate`/`draft`/`not_assessed`/`public_conditional` (ADR-009): é publicado marcado como não revisado. A execução registra em `analysis_runs`:
   - pares gerados por tipo;
   - pares gravados;
   - pares não explorados, além do limite.
   
   Candidato lexical não é hipótese nem conflito: é só um par que merece leitura.
2. **Triagem por agentes.** Investigador e contestador (ADR-005) leem os candidatos mais bem ranqueados, dentro de um limite de execução. A amostra aleatória continua como exploração fora dos agrupamentos conhecidos.
3. **Formalização sob demanda.** Só as hipóteses mantidas pelo contestador viram IR (spec 02).
4. **SMT e Lean**, como abaixo, e revisão humana antes de publicar (T08).

Embeddings e grafo de remissões entram como novos detectores do passo 1 quando houver medida de que acrescentam candidatos úteis. Não se usa só similaridade semântica, porque textos que se contradizem podem usar vocabulários diferentes.

Indexar ações, sujeitos, equivalências revisadas, competência, tempo e dependências. Incluir caminhos transitivos relevantes e SCC. Gerar candidatos tipados: direct, chained, temporal, numeric, circular_dependency, competence, gap_candidate, principle_tension. Ciclo/gap/tensão é diagnóstico, não automaticamente prova de contradição. Para prazos usar restrições sobre eventos distintos com ordem e unidades, e considerar hipóteses de calendário. Para cada candidato guardar consulta, resultado e testemunha factível. SMT-LIB 2 por compilador determinístico; nomes únicos de asserts mapeados a regras/premissas. Z3 com limites de tempo e memória. `unsat core` é subconjunto explicativo, não necessariamente mínimo; redução por remoção é opcional, com timeout e resultado informado. SAT significa satisfatível apenas no contexto analisado; UNKNOWN e erro são estados distintos.

## Exemplo sintético demonstrável
Regra A: se empresa pertence a X e não há exceção, divulgar. Regra B: se empresa pertence a Y, não divulgar. Contexto possível X ∧ Y ∧ ¬exceção. Compilação do cumprimento:
```smt2
(set-option :produce-unsat-cores true)
(declare-const x Bool)
(declare-const y Bool)
(declare-const exception Bool)
(declare-const disclose Bool)
(assert (! x :named ctx_x))
(assert (! y :named ctx_y))
(assert (! (not exception) :named ctx_no_exception))
(assert (! (=> (and x (not exception)) disclose) :named rule_a))
(assert (! (=> y (not disclose)) :named rule_b))
(check-sat)
(get-unsat-core)
```
Antes disso, checar as três condições contextuais separadamente. O exemplo não é lei brasileira.

Lean ilustrativo (a ser efetivamente executado pelo agente):
```lean
theorem syntheticConflict
    (X Y Exception Disclose : Prop)
    (hx : X) (hy : Y) (he : ¬ Exception)
    (a : X ∧ ¬ Exception → Disclose)
    (b : Y → ¬ Disclose) : False := by
  exact (b hy) (a ⟨hx, he⟩)
#print axioms syntheticConflict
```
Esse teorema formaliza a impossibilidade de cumprimento sob premissas declaradas; não certifica a existência real de uma empresa X/Y nem a tradução do texto. O compilador deve associar cada hipótese à IR e cada hipótese contextual à testemunha/justificativa. Não aceitar enunciado arbitrário só porque o kernel aceita sua prova.

## Verificação
Gerar enunciado a partir de IR canonizada + cenário; comparar hash e estrutura esperada com enunciado compilado (sem bypass pelo LLM). Biblioteca Lean revisada; permitir apenas imports fixados e táticas autorizadas. Executar ambiente descartável sem rede, sem segredos, usuário não privilegiado, FS somente leitura exceto scratch, timeouts, CPU/RAM e limites de saída. Processo separado; tratar falha de sandbox como falha de verificação. `lake build` ou comando oficial equivalente validado no T00; executar `#print axioms` e validar dependências transitivas; bloquear `sorryAx`, `Lean.trustCompiler`, novos axiomas, `sorry`, `admit`, imports desconhecidos e metaprogramação não autorizada. Allowlist mínima de axiomas fundacionais da versão, justificada por ADR. Rechecagem independente com `lean4checker` quando disponível e validada. Prova não aceita por mero exit code zero. SMT UNSAT sozinho não vira prova Lean verificada. Guardar versão, comando, hashes, stdout/stderr saneados, duração, enunciado e prova; publicar artefato `.lean` e instruções.

## Estados multidimensionais
`logical_status`: candidate, context_infeasible, satisfiable_in_scope, smt_unsat, unknown, proof_failed, proof_verified. `semantic_status`: draft, reviewed, disputed, rejected. `legal_status`: not_assessed, possible_resolution, resolved_by_precedence, disputed, judicial_decision_linked. `publication`: private, public_conditional, public_reviewed, withdrawn. Mostrar separadamente. Regras de hierarquia, especialidade, sucessão, competência e exceções precisam de justificativa e revisão; não aplicar automaticamente uma ordem total a todas as normas. O conflito bruto é preservado. Nenhuma decisão judicial é inferida sem fonte. Publicar só dossiês com proveniência completa. Sem revisão editorial, a publicação é `public_conditional`, marcada como não revisada, com o método e as limitações (ADR-009); prova verificada e revisão jurídica não são sinônimos.

## Aceite
Casos sintéticos: direto, indireto por cadeia, sobreposição impossível, exceção ativa, períodos disjuntos, obrigação com permissão fraca, prazos incompatíveis, contexto desconhecido, solver timeout, prova com sorryAx, prova de enunciado diferente. Proibir promoção indevida em cada caso. Reproduzir os resultados em ambiente limpo e comparar hashes canônicos e estados, não duração.
