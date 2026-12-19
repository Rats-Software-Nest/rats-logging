# Auditoria prévia

Em 19/12/2026, `origin` apontava para o repositório privado
[Rats-Software-Nest/rats-logging](https://github.com/Rats-Software-Nest/rats-logging).
O diretório local ainda não existia. O clone de `develop` trouxe também
`origin/main`. As duas branches apontavam para
[`e50047c`](https://github.com/Rats-Software-Nest/rats-logging/commit/e50047ce7cdbe709ffca0406e479fe633af99574),
o único commit e com apenas `README.md`. A listagem direta do GitHub retornou
zero tags, releases, PRs (qualquer estado), issues (qualquer estado) e workflows.
O clone inicial estava limpo e tinha apenas o checkout de `develop`. A branch
`feat/logging-v1` foi criada em worktree separado a partir dessa base.

A API de regras de `develop` e `main` retornou HTTP 403 com mensagem de plano.
A consulta ao site Pages retornou HTTP 404. A consulta a `rats-docs` retornou
HTTP 404. O repositório organizacional `.github` existe, mas a consulta de
`.github/workflows` retornou HTTP 404. Esses resultados descrevem o acesso
verificado nessa data. A pasta `rats/software/bibliotecas` no Drive ainda
carecia do subdiretório `rats-logging`.

## Decisões e fontes

A [aprovação de 18/12/2026](https://chatgpt.com/c/6b252f2f-efd8-83e9-8554-d7f59b5cb867)
registra logging obrigatório, armazenamento XDG de cada aplicação e separação
entre padrões, mecanismos de biblioteca e políticas de aplicação. Os valores
de retenção e o visualizador `rats-logs` permaneceram propostas. A especificação
oficial local consolida a cobertura, a correlação, a privacidade e a preservação
das interfaces. A documentação segue a especificação Sphinx v1, reconciliada
com a versão do Drive. O registro de terminal LOG01–LOG25 é uma fonte para a
integração com o emulador, com escopo restrito ao rats-terminal.

## Auditoria estática de consumidores

| Projetos | Evidência e implicação |
| --- | --- |
| rats-core, rats-config, rats-runtime | Contratos de aplicação, configuração em camadas e tarefas continuam independentes. A modularização do runtime atribui mecanismos de diagnóstico ao rats-logging. |
| rats-input, rats-widgets, rats-wgpu | As fontes locais inspecionadas carecem de coletor compartilhado. O workspace widgets documenta que retenção e caminhos pertencem à aplicação. |
| rats-terminal, rats-term | LOG01–LOG25 descrevem instrumentação via tracing, sem coleta no núcleo, com exclusão de conteúdo PTY. No rats-term, a integração caberá ao ponto de entrada da aplicação. |
| rats-editor | `LoggingPolicy` é configuração da aplicação e a CLI escreve diagnósticos em stderr. O guia local deixa a adoção de rats-logging para uma integração futura. |
| rats-music, rats-chatgpt | A busca nos manifestos e fontes locais careceu de inicialização tracing e de um coletor reutilizável. |
| rats-wak | O plano pede armazenamento por aplicação, proteção, correlação e uma versão estável antes da adoção. |
| rats-claude | Diagnósticos de workers chegam por mensagens da aplicação. Os arquivos de testes do protocolo exercitam erros locais e não constituem um coletor compartilhado. |

A inspeção dos consumidores foi estática. Sua compilação e sua migração são
ciclos próprios. Nenhum código de coleta preexistente ou PR do rats-logging
foi encontrado para reaproveitar.
