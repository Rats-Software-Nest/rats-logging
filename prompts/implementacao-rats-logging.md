# Implementação da biblioteca rats-logging

## 1. Objetivo

Implementar a biblioteca compartilhada `rats-logging`, responsável pela infraestrutura padronizada de logs, diagnóstico e observabilidade do ecossistema rats.

A biblioteca deverá atender aplicações TUI, GUI, CLI, híbridas, desktop e serviços, evitando que cada aplicação implemente sua própria infraestrutura de logging.

- Repositório: https://github.com/Rats-Software-Nest/rats-logging
- Diretório local: `/home/jpbeckner/rats/software/bibliotecas/rats-logging`
- Linguagem: Rust.
- Branch de integração: `develop`.
- Branch estável: `main`.

## 2. Leitura obrigatória

Antes de realizar qualquer alteração:

1. Leia `/home/jpbeckner/rats/AGENTS.md`.
2. Leia os arquivos `AGENTS.md` aplicáveis ao projeto.
3. Localize e leia integralmente a especificação Logs v1 aprovada.
4. Leia a documentação arquitetural do ecossistema rats.
5. Leia a política de branches, versionamento, releases e CI.
6. Leia a especificação de Documentação Sphinx v1.
7. Localize todos os documentos, planos e decisões existentes sobre o rats-logging.
8. Consulte o backup no Google Drive quando necessário.

As especificações e decisões previamente aprovadas têm prioridade sobre as sugestões presentes neste prompt.

Não substitua decisões aprovadas por novas decisões arquiteturais sem justificativa.

## 3. Auditoria prévia à implementação

Não presuma que o repositório esteja vazio ou que nenhuma implementação tenha sido iniciada.

Verifique:

- Estrutura local do projeto.
- Raiz do repositório Git.
- Remoto `origin`.
- Branches locais e remotas.
- Worktrees existentes.
- Histórico de commits.
- Tags e releases.
- PRs abertos.
- PRs fechados.
- PRs mergeados.
- Issues abertas e fechadas.
- Código-fonte existente.
- Testes existentes.
- Documentação existente.
- Workflows de CI.
- Implementações de logging nas demais bibliotecas e aplicações rats.

Analise especialmente:

- rats-core;
- rats-config;
- rats-runtime;
- rats-input;
- rats-widgets;
- rats-wgpu;
- rats-terminal;
- rats-term;
- rats-editor;
- rats-music;
- rats-wak;
- rats-chatgpt;
- rats-claude.

Identifique funcionalidades já implementadas, duplicações, incompatibilidades, dependências, decisões pendentes e possíveis conflitos com trabalhos em andamento.

Não duplique implementações presentes em outros PRs.

Produza um relatório de auditoria antes de iniciar a implementação.

## 4. Princípios arquiteturais

O rats-logging deverá seguir os seguintes princípios:

- Modularidade.
- Baixo acoplamento.
- Baixo overhead.
- Segurança por padrão.
- API pública estável e idiomática em Rust.
- Compatibilidade com aplicações síncronas e assíncronas.
- Independência de interfaces gráficas.
- Independência de frameworks de aplicações.
- Suporte a múltiplas aplicações e sessões.
- Facilidade de integração.
- Testabilidade.
- Portabilidade, com Linux como plataforma prioritária.
- Ausência de dependências circulares.
- Ausência de dependências desnecessárias.

A biblioteca deverá fornecer mecanismos de logging, enquanto as aplicações permanecem responsáveis pelas políticas de uso, configuração, armazenamento e retenção, conforme estabelecido na especificação Logs v1.

Não implemente um novo sistema de instrumentação do zero caso bibliotecas consolidadas atendam adequadamente aos requisitos.

Avalie especialmente `tracing`, `tracing-subscriber`, `tracing-appender` e a interoperabilidade com o ecossistema `log`.

Justifique tecnicamente as dependências escolhidas.

## 5. Escopo funcional

Implemente os recursos abaixo conforme sua compatibilidade com a especificação aprovada.

### 5.1. Logging fundamental

- Logs estruturados.
- Eventos de diagnóstico.
- Campos estruturados e metadados.
- Níveis TRACE, DEBUG, INFO, WARN e ERROR.
- Identificação da aplicação.
- Identificação de módulos.
- Identificação de sessões.
- Timestamps.
- Contexto de execução.
- Registro de erros e suas cadeias de causas.

### 5.2. Instrumentação

- Spans.
- Contexto hierárquico.
- Instrumentação de operações.
- Instrumentação de tarefas assíncronas.
- Correlação de eventos.
- Medição da duração de operações.
- Propagação de contexto quando aplicável.

### 5.3. Saídas

- Terminal.
- Standard error.
- Arquivos.
- Saída textual legível.
- Saída JSON estruturada.
- Múltiplos destinos simultâneos.
- Destinos extensíveis quando tecnicamente justificável.
- Funcionamento sem terminal interativo.
- Compatibilidade com aplicações TUI sem corromper a interface.

### 5.4. Configuração

- Nível mínimo de logging.
- Filtros por módulo.
- Filtros por aplicação.
- Configuração programática.
- Configuração por variáveis de ambiente.
- Ativação e desativação de destinos.
- Configuração de formatos.
- Integração com rats-config quando apropriado.
- Configurações tipadas.
- Validação de configurações.
- Configuração individual por aplicação.

Não torne rats-config uma dependência obrigatória caso seja possível manter a integração desacoplada.

### 5.5. Armazenamento

- Suporte a caminhos definidos pela aplicação.
- Escrita segura em arquivos.
- Rotação de arquivos.
- Políticas configuráveis de retenção.
- Limitação do crescimento dos logs.
- Tratamento de falhas de escrita.
- Tratamento de permissões insuficientes.
- Encerramento seguro.
- Flush explícito.
- Prevenção de perda silenciosa de eventos.

Respeite rigorosamente a divisão de responsabilidades estabelecida em Logs v1.

### 5.6. Concorrência e desempenho

- Thread safety.
- Suporte a múltiplos produtores.
- Escrita não bloqueante quando apropriada.
- Filas limitadas.
- Política explícita de backpressure.
- Tratamento de saturação das filas.
- Encerramento ordenado.
- Controle do consumo de memória.
- Redução de alocações desnecessárias.

Não permita que falhas de logging provoquem recursão infinita ou comprometam desnecessariamente a aplicação.

### 5.7. Segurança e privacidade

- Mecanismos explícitos de redação de informações sensíveis.
- Prevenção de exposição de senhas.
- Prevenção de exposição de tokens.
- Prevenção de exposição de chaves de API.
- Prevenção de exposição de credenciais.
- Tratamento de caracteres de controle.
- Prevenção de log injection.
- Documentação dos limites dos mecanismos de redação.
- Permissões de arquivos adequadas.
- Ausência de telemetria externa habilitada por padrão.

Não presuma que seja possível identificar automaticamente todas as informações sensíveis.

### 5.8. Diagnóstico de falhas

- Registro contextualizado de erros.
- Suporte a backtraces quando apropriado.
- Integração opcional com panic hooks.
- Preservação de panic hooks existentes.
- Comportamento seguro durante falhas internas.
- Diagnóstico de problemas na própria infraestrutura de logging.
- Tratamento de inicialização duplicada.

### 5.9. Integração com o ecossistema

Prepare contratos e exemplos de integração com:

- rats-core;
- rats-config;
- rats-runtime;
- aplicações CLI;
- aplicações TUI;
- aplicações GUI;
- aplicações híbridas;
- serviços.

Evite alterar outros repositórios neste primeiro ciclo, salvo quando indispensável e devidamente justificado.

## 6. Organização arquitetural

Defina a organização interna com base na auditoria e nos requisitos aprovados.

Considere os seguintes domínios de responsabilidade:

- Configuração.
- Inicialização.
- Eventos.
- Formatação.
- Filtros.
- Destinos.
- Armazenamento.
- Rotação.
- Retenção.
- Contexto.
- Instrumentação.
- Segurança.
- Diagnóstico.
- Erros.
- Encerramento.
- Integrações.

Esses domínios são sugestões de separação lógica, não uma exigência de criar um crate para cada domínio.

Comece com a menor arquitetura que satisfaça adequadamente os requisitos.

Utilize features opcionais quando elas reduzirem dependências e permitirem diferentes perfis de aplicação.

## 7. Plano de implementação

Após a auditoria, produza ou atualize um plano de implementação detalhado.

Organize o trabalho nas seguintes fases, adaptando-as ao estado real do projeto.

### Fase 0 — Auditoria e fundação

- Auditoria do código e dos PRs.
- Recuperação das decisões aprovadas.
- Análise de dependências.
- Definição arquitetural.
- Estrutura Cargo.
- Configuração do CI.
- Documentação inicial.

### Fase 1 — Núcleo

- Contratos públicos.
- Configuração tipada.
- Inicialização.
- Níveis.
- Eventos estruturados.
- Filtros.
- Tratamento de erros.

### Fase 2 — Instrumentação e formatação

- Spans.
- Contexto.
- Correlação.
- Formatação textual.
- Formatação JSON.
- Instrumentação assíncrona.

### Fase 3 — Destinos e armazenamento

- Terminal.
- Standard error.
- Arquivos.
- Múltiplos destinos.
- Rotação.
- Retenção.
- Flush.
- Encerramento seguro.

### Fase 4 — Concorrência e desempenho

- Filas.
- Escrita não bloqueante.
- Backpressure.
- Testes de concorrência.
- Benchmarks.
- Controle de recursos.

### Fase 5 — Segurança e diagnóstico

- Redação de informações sensíveis.
- Segurança de arquivos.
- Sanitização.
- Diagnóstico de falhas.
- Panic hooks opcionais.
- Testes de segurança.

### Fase 6 — Integração

- Exemplos CLI.
- Exemplos TUI.
- Exemplos GUI.
- Exemplos assíncronos.
- Exemplos para serviços.
- Integração com bibliotecas compartilhadas.
- Guia de migração para aplicações existentes.

### Fase 7 — Estabilização

- Revisão da API pública.
- Revisão arquitetural.
- Testes de integração.
- Benchmarks finais.
- Documentação completa.
- Changelog.
- Preparação para release.

Cada fase deverá possuir objetivos, entregáveis, dependências, critérios de aceitação e testes.

Não reimplemente fases ou funcionalidades já concluídas e validadas.

## 8. Documentação

Siga integralmente a especificação Documentação Sphinx v1 do ecossistema rats.

Utilize Sphinx e MyST conforme o padrão aprovado.

Mantenha, conforme aplicável:

- README.md.
- AGENTS.md.
- CHANGELOG.md.
- Documentação arquitetural.
- Especificação técnica.
- Plano de implementação.
- Relatório de auditoria.
- Registro de decisões arquiteturais.
- Referência da API.
- Guia de configuração.
- Guia de integração.
- Guia de migração.
- Guia de segurança.
- Exemplos.
- Relatório de desempenho.
- Documentação de limitações conhecidas.

Documente todos os itens relevantes da API pública com Rustdoc.

Mantenha a documentação atualizada durante a implementação, não apenas ao final.

## 9. Testes e qualidade

Implemente testes unitários, de integração, concorrência, segurança e regressão.

Inclua testes para:

- Inicialização.
- Inicialização duplicada.
- Filtragem.
- Formatação.
- Serialização JSON.
- Escrita em arquivos.
- Rotação.
- Retenção.
- Permissões insuficientes.
- Falhas de escrita.
- Saturação de filas.
- Concorrência.
- Encerramento.
- Flush.
- Redação de informações sensíveis.
- Caracteres de controle.
- Compatibilidade entre features.

Execute, conforme aplicável:

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets --all-features --locked --jobs 5
cargo clippy --workspace --all-targets --all-features --locked --jobs 5 -- -D warnings
cargo test --workspace --all-features --locked --jobs 5
cargo test --workspace --no-default-features --locked --jobs 5
cargo doc --workspace --all-features --no-deps --locked --jobs 5
```

Valide também as combinações relevantes de features e execute a compilação da documentação Sphinx.

Utilize pelo menos cinco jobs nos comandos Cargo que compilam código, quando houver recursos disponíveis.

Não desabilite testes, warnings ou verificações apenas para obter aprovação do CI.

## 10. Git e GitHub

Siga obrigatoriamente a política Git do ecossistema rats.

1. Confira a raiz do repositório e o remoto `origin`.
2. Verifique alterações locais e trabalhos em andamento.
3. Mantenha o clone original na branch `develop`.
4. Atualize `develop` por fast-forward a partir de `origin/develop`.
5. Crie um worktree separado para a implementação.
6. Crie uma branch própria a partir da `develop` atualizada.
7. Realize a implementação exclusivamente no worktree.
8. Faça commits organizados e semanticamente coerentes.
9. Execute todas as validações.
10. Envie a branch ao GitHub.
11. Abra um PR com destino à `develop`.
12. Realize code review.
13. Corrija os apontamentos bloqueantes.
14. Revise novamente o diff caso ele seja alterado após a aprovação.
15. Aguarde a aprovação exigida e o sucesso dos checks obrigatórios.
16. Realize o merge pelo PR somente quando todos os requisitos estiverem satisfeitos.
17. Atualize o clone original.
18. Remova o worktree após a confirmação do merge.
19. Verifique a remoção com `git worktree list`.

Se houver bloqueios de permissões, CI ou revisão, mantenha o PR aberto e informe os requisitos pendentes.

Nunca contorne proteções de branches.

As dependências compartilhadas do ecossistema devem utilizar versões estáveis publicadas na `main`, conforme a política aprovada.

Não publique releases diretamente a partir de `develop`.

## 11. Sincronização com o Google Drive

A pasta `/home/jpbeckner/rats` é a referência local para sincronização.

Mantenha o backup do Google Drive atualizado com:

- Todos os arquivos Markdown criados ou modificados.
- Toda a estrutura de diretórios do projeto.
- Pastas vazias.
- Documentação.
- Planos.
- Auditorias.
- Decisões arquiteturais.
- Prompts de implementação.

Preserve nomes e caminhos relativos.

Salve uma cópia deste prompt em:

`/home/jpbeckner/rats/software/bibliotecas/rats-logging/prompts/implementacao-rats-logging.md`

Crie a pasta `prompts/` caso ainda não exista.

Sincronize também esse arquivo com o Google Drive.

## 12. Autonomia de implementação

Execute todas as fases de maneira sequencial e incremental.

Não interrompa o trabalho para solicitar aprovação de decisões técnicas rotineiras, correções simples ou escolhas de implementação que estejam dentro do escopo aprovado.

Solicite aprovação apenas quando uma decisão:

- Contrariar uma especificação aprovada.
- Alterar significativamente a arquitetura do ecossistema.
- Introduzir uma dependência estrutural relevante.
- Exigir mudanças incompatíveis em outras bibliotecas.
- Envolver riscos relevantes de segurança.
- Exigir alterações destrutivas.

Registre as decisões técnicas tomadas autonomamente.

Caso uma fase encontre um bloqueio, avance nas atividades independentes que possam ser realizadas com segurança.

Não declare uma funcionalidade concluída sem implementação e validação efetivas.

## 13. Relatório final

Ao concluir, apresente:

- Resultado da auditoria inicial.
- Funcionalidades preexistentes.
- Funcionalidades implementadas.
- Funcionalidades reaproveitadas.
- Arquitetura final.
- Estrutura de módulos e crates.
- Dependências escolhidas e justificativas.
- API pública.
- Exemplos de utilização.
- Resultados dos testes.
- Resultados dos benchmarks.
- Estado do CI.
- Estado do code review.
- Commits realizados.
- Links dos PRs.
- Estado do merge.
- Estado dos worktrees.
- Estado da sincronização com o Google Drive.
- Decisões tomadas autonomamente.
- Limitações conhecidas.
- Dívidas técnicas.
- Pendências.
- Próximos passos recomendados.

## 14. Ordem inicial de execução

Comece agora.

Primeiro, leia os arquivos de instruções, recupere a especificação Logs v1 e audite o código, os commits e todos os PRs existentes.

Em seguida, elabore ou atualize o plano de implementação considerando o estado real do projeto e execute todas as fases aplicáveis.

Não se limite a produzir um planejamento. O objetivo deste prompt é implementar, testar, documentar e integrar efetivamente o rats-logging ao ecossistema rats, respeitando todos os requisitos de qualidade e governança.