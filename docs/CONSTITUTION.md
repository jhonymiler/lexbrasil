# Constituição do projeto

**C01 — Evidência antes de conclusão.** Toda conclusão publicada aponta para versões imutáveis de dispositivos e fontes, representação formal, interpretação, contexto e método utilizado.

**C02 — Prova não é interpretação.** Uma prova Lean certifica uma proposição formal dadas premissas; não certifica a tradução jurídica, a constitucionalidade ou a aplicação concreta. Separar estado lógico, revisão semântica e situação jurídica.

**C03 — Ausência de evidência não é consistência.** Falhas de coleta, formalização parcial, timeout, `unknown`, escopo omitido e hipóteses não demonstradas devem permanecer visíveis. Nunca prometer encontrar todas as contradições em linguagem natural.

**C04 — Semântica e tempo.** Não confundir obrigação com fato, permissão fraca com direito positivo, texto revogado com vigente, exceção com contradição, tensão principiológica com impossibilidade formal. Conservar versões e intervalos.

**C05 — Provas auditáveis.** Lean sem `sorry`, `admit`, axiomas novos ou mecanismos não autorizados de confiança; inspeção transitiva de axiomas, fontes e ambiente fixados. Hipóteses explícitas no enunciado, nunca esconder o próprio resultado entre as premissas.

**C06 — Implementação portável.** Laravel Rust oficial é obrigatório no núcleo. A publicação pública deve funcionar como conteúdo estático sem servidor, banco ou segredo no browser. Qualquer API é extensão, não dependência.

**C07 — Segurança e custo.** Sem execução de código arbitrário a partir da legislação ou navegador. Isolar solvers e prova; limitar CPU, RAM, tempo, rede, tamanho, concorrência e custo LLM. Segredos apenas em execução privada.

**C08 — Imutabilidade e transparência.** Snapshots identificados por versão e hashes, metodologia e changelog públicos. Revisões não apagam histórico. Produção sem fixtures falsas; demo isolada e identificada em cada tela/exportação.

**C09 — Uso responsável.** Não atribuir intenções políticas, ilegalidade, nulidade ou culpa automaticamente. Exibir fontes primárias, incerteza e revisão humana, sem orientar descumprimento de lei. Minimizar dados pessoais de documentos externos.

**C10 — Acessibilidade e sobriedade.** Interface responsiva, WCAG 2.2 AA como alvo, sem cor como único indicador, navegação de teclado, alternativa tabular aos grafos, sem verde e sem decoração que comprometa leitura.

## Alterações
Mudanças nesses princípios exigem ADR explícito e atualização das specs, contratos e testes afetados. Não relaxar C01–C09 para acelerar demonstração.
