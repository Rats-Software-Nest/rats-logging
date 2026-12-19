# Integração e migração

## Aplicações

No início, configure um `Logger`, emita o evento de inicialização e retenha o
handle até o final. Registre operações relevantes, falhas com causa segura,
tentativas de recuperação e encerramento. Aguarde produtores e chame
`shutdown` antes de sair. Consulte `stats` após drenar para contabilizar
perdas e falhas. Use `install_global` apenas se o processo inteiro puder
compartilhar uma configuração. Use `in_scope` ou `dispatch` para instâncias
independentes no mesmo processo.

- **CLI**. O exemplo executável `cargo run --example cli --locked --jobs 5`
  grava diagnóstico em stderr e preserva stdout para o resultado.
- **TUI**. Configure um destino de arquivo enquanto a tela alternativa estiver
  ativa. Use, por exemplo, `Config::new("rats-tui", LevelFilter::INFO,
  vec![Destination::file(Format::Text, log_path, policy)])` antes de entrar no
  modo raw. Após restaurar o terminal, a aplicação pode apresentar a
  localização do log ou um erro de encerramento.
- **GUI e híbrida**. Crie o logger antes de iniciar o loop de eventos. Use um
  arquivo ou writer que não altere a renderização. No modo híbrido, a
  aplicação pode escolher o destino por modo e conservar o mesmo esquema
  de eventos. Mantenha a configuração própria da interface no aplicativo.
- **Serviços**. O exemplo `cargo run --example service --locked --jobs 5 --
  /caminho/privado/servico.log` usa JSON e fila limitada. Operadores também
  podem direcionar stderr para o gerenciador de serviços.

## Bibliotecas compartilhadas

- **rats-core**. Use targets como `rats_core::operation` e nomes de evento
  estáveis. O ponto de entrada da aplicação inicializa a coleta.
- **rats-config**. Carregue e valide o perfil do aplicativo com as suas
  camadas. Mapeie os valores finais para `Config`, `Delivery` e
  `FilePolicy`. Escolha a precedência entre arquivo, ambiente e argumentos
  no código consumidor.
- **rats-runtime**. Propague um span e um dispatcher ao colocar tarefas em
  outro executor, worker ou thread. Uma thread pode usar
  `tracing::dispatcher::with_default` com o dispatcher capturado.

```rust
use rats_logging::tracing::{self, Instrument, instrument::WithSubscriber};

let operation = logger.in_scope(|| {
    tracing::info_span!("load_document", operation_id = "job-42")
});
let future = async move {
    tracing::info!(event = "document.loaded", "Documento carregado");
};
let task = future.instrument(operation).with_subscriber(logger.dispatch().clone());
// Entregue task ao executor escolhido pela aplicação.
```

## Roteiro de migração

1. Liste os diagnósticos escritos diretamente no terminal ou em arquivos e
   a configuração do coletor atual.
2. Transfira inicialização, política e encerramento para o ponto de entrada.
   Quando a aplicação já possuir um logger global, coordene a troca ou use
   dispatchers de escopo durante a migração.
3. Substitua diagnósticos de bibliotecas por eventos tracing. Quando uma
   dependência usar o facade `log`, ative a ponte uma vez no processo.
4. Verifique stdout, renderização, correlacionamento, cobertura de falhas,
   permissões, concorrência e encerramento nos modos que a aplicação suporta.
