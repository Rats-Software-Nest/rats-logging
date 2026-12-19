# Configuração

O consumidor escolhe o identificador da aplicação, os destinos, o nível
mínimo e a política de armazenamento. O crate requer Rust 1.92 ou superior.
Para integração local, declare uma dependência Cargo por caminho apontando
para o checkout autorizado. Para produção, use uma tag da `main` quando
houver uma release estável. O crate está marcado com `publish = false`.

| Escolha | API |
| --- | --- |
| Identidade | `Config::new(app, level, destinations)` e `Config::session_id`. |
| Filtros por target | `Config::set_filter("info,rats_core=debug,other=off")` ou `Config::filter`. |
| Variável de ambiente | `Config::apply_env_filter("RATS_NOME_LOG")`. O nome é definido pela aplicação. |
| Destino | `Destination::stderr`, `Destination::file` e `Destination::writer`. Uma lista vazia desativa a coleta. |
| Formato | `Format::Text` para leitura e `Format::Json` para processamento. Escolha por destino. |
| Concorrência | `Delivery::Inline` ou `Delivery::Queued` com capacidade e backpressure explícitos. |

`TRACE`, `DEBUG`, `INFO`, `WARN` e `ERROR` são os níveis de evento. O filtro
também aceita `off`. Uma variável ausente preserva o filtro programático.
Um valor inválido retorna erro sem incorporar o texto da configuração ao
diagnóstico. Uma lista de targets substitui as regras anteriores. Se a lista
omitir a diretiva geral, o filtro preserva o nível mínimo anterior.

## Armazenamento no Linux

O padrão rats Filesystem Standard coloca logs em
`$XDG_STATE_HOME/rats/<app>/logs/` ou em
`~/.local/state/rats/<app>/logs/` quando a variável estiver ausente ou
inválida conforme XDG. O ponto de entrada resolve o caminho, cria o diretório
privado e passa o caminho completo. O coletor exige o diretório pai
existente e não resolve XDG. Para serviços, a aplicação também pode receber
um caminho autorizado pelo operador.

Escolha `max_bytes` para impor tamanho por arquivo, `daily` para mudar de
arquivo no primeiro evento após a mudança de dia UTC e `retain_count` e/ou
`retain_age` para limitar arquivos arquivados. As duas condições de retenção
são aplicadas quando ambas forem definidas. O orçamento de disco requer
tamanho por arquivo e quantidade de arquivos. Sem limites configurados,
`FilePolicy::default()` permite crescimento do arquivo ativo. Cada destino
reserva os nomes `<arquivo>.rats.lock` e `<arquivo>.rats.<sequência>[.gz]`.
Use um arquivo distinto por instância de processo se elas rodarem
simultaneamente. A saída em stderr e writers da aplicação pode operar sem
terminal interativo.

## Features Cargo

| Feature | Recurso |
| --- | --- |
| Base, sem features | Texto, JSON, tracing, fila, rotação e retenção. |
| `compression` | Compressão gzip em arquivos rotacionados quando `FilePolicy::gzip` estiver ativo. |
| `log-compat` | `install_log_bridge()` para coleta do facade `log` no mesmo dispatcher. |
| `panic-hook` | Instalação explícita de panic hook encadeado ao anterior. |
