# Instruções do rats-logging

- Siga as especificações vigentes do ecossistema rats e o seu AGENTS.md na
  raiz do checkout local. O registro de fontes está em
  [auditoria](docs/development/auditoria.md).
- Preserve `develop` como integração e `main` como estável. Implemente em
  worktree separado, revise o diff do PR após cada mudança e aguarde CI e
  documentação.
- A aplicação define configuração, perfil, destino, caminho, retenção e
  ciclo de vida. Instrumente bibliotecas com tracing e inicialize o coletor
  apenas no aplicativo.
- Use pelo menos cinco jobs nos comandos Cargo de compilação quando houver
  capacidade. Valide Sphinx com avisos tratados como erros e gere Rustdoc.
- Guarde prompts em `prompts/` e espelhe no Drive/rats a estrutura e os
  Markdown alterados.
