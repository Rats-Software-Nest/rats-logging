# Plano de implementação

| Fase | Entrega e dependência | Aceitação e verificação |
| --- | --- | --- |
| 0 | Auditoria, fontes aprovadas, manifesto, CI e Sphinx. | Base identificada, worktree isolado, builds estritos configurados. |
| 1 | Config e ciclo de vida do coletor sobre tracing. Depende da fundação. | Filtros, configuração por ambiente escolhida pela aplicação e inicialização local/global testados. |
| 2 | Eventos com timestamps, campos, spans e saídas texto/JSON. Depende do coletor. | Registro estruturado, correlação assíncrona e escapes validados. |
| 3 | Destinos explícitos e arquivos privados com rotação e retenção. Depende da serialização. | Flush, colisões, retenção, falhas e permissões testados. |
| 4 | Entrega inline e fila limitada com backpressure. Depende dos destinos. | Saturação, drenagem e concorrência cobertas; benchmark em release executado. |
| 5 | Redação, limites de campos, diagnóstico de perdas e panic hook optativo. Depende do pipeline. | Testes de redação, controles, recursão, hook e falhas de escrita. |
| 6 | Exemplos e guia de integração com CLI, TUI, GUI, tarefas e serviços. Depende da API. | Exemplos compilados junto aos demais alvos; política e caminhos permanecem no aplicativo. |
| 7 | Revisão de API e diff, changelog, docs finais e checks do PR. Depende das validações. | Combinações de features, Cargo e Sphinx aprovados; promoção estável depende de PR próprio. |
