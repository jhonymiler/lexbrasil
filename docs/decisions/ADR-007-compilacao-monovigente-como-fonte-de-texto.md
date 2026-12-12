# ADR-007 — Compilação monovigente do Senado/Câmara como fonte de texto

**Estado:** aceita · 09/12/2026 · T05

## Contexto
normas.leg.br publica texto estruturado para poucas leis. Das 5.462 leis vigentes catalogadas até esta data, só 78 tinham texto; CDC, ECA, Lei 8.112, LDB e CTB estavam só com metadados. O usuário pediu que, nesses casos, o texto viesse de livros com as leis vigentes.

Sondagem de 09/12/2026:
- A Biblioteca Digital do Senado (Edições Técnicas, EPUB e PDF) responde com um desafio JavaScript anti-robô.
- A Biblioteca Digital da Câmara (Edições Câmara) responde 403 a clientes que não são navegador.
- A LEGIN da Câmara responde 403 e o Planalto recusa a conexão TLS.

Nenhum desses bloqueios foi contornado.

O detalhe `GET legis.senado.leg.br/dadosabertos/legislacao/{id}` lista publicações. Duas delas são compilações com só a redação em vigor:
- "Compilação Monovigente" (`ATMVA`, Senado);
- "Compilação Monovigente na CD" (`ATMVACD`, Câmara dos Deputados).

As duas trazem `dataAtualizacao` e são servidas em HTML por `legis.senado.leg.br/norma/{id}/publicacao/{idBinario}`, sem bloqueio. É material oficial e mais recente que um livro com data de edição.

## Decisão
1. `lexbrasil:collect --scope federal --compiled` percorre as normas sem texto vigente. Para cada uma, lê o detalhe no Senado e, se houver `ATMVA` (preferida) ou `ATMVACD`, baixa a compilação e a analisa com o parser HTML (`parse_compiled`). Capturas, bytes e hashes são gravados como nas demais fontes.
2. O texto de normas.leg.br, que tem histórico de redações, sempre prevalece: o passo só visita normas sem texto. Uma captura só de metadados não cria versão vazia; antes, uma versão vazia escondia o texto de outra fonte.
3. Validade dos dispositivos compilados: início desconhecido e fim em aberto. A compilação diz o que vigora na data de atualização, não desde quando. Notas da Câmara ("Inciso acrescido pela…") ficam como notas editoriais.
4. Dispositivos só com "(VETADO)" ou "(Revogado)" não entram no texto vigente; a contagem vai para o diagnóstico da captura.
5. O leitor mostra a compilação, a data de atualização e o aviso de que ela não substitui o DOU.

## Consequências
- Normas sem compilação continuam só com metadados. São sobretudo atos de efeito concreto, como os de crédito suplementar, cuja publicação original existe apenas como imagem no DOU. O número fica no relatório de cobertura.
- `--reparse` não relê compilações. Para aplicar correções do parser, rode `--compiled --refresh`, que baixa de novo as normas cujo texto atual veio de compilação.
- Livros (EPUB e PDF) ficam como alternativa caso a compilação deixe de existir para alguma norma importante. Isso depende de acesso sem desafio anti-robô.
