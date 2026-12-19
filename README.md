# rats-logging

Biblioteca Rust para logs estruturados e diagnóstico de aplicações rats.
Cada aplicação define seu filtro, seus destinos e a política de armazenamento.
Bibliotecas internas podem emitir eventos via `tracing`, independentemente da
presença de um coletor.

```rust
use rats_logging::{Config, Destination, Format, LevelFilter, Logger, tracing};

fn main() -> Result<(), rats_logging::Error> {
    let mut config = Config::new(
        "rats-example",
        LevelFilter::INFO,
        vec![Destination::stderr(Format::Text)],
    );
    config.apply_env_filter("RATS_EXAMPLE_LOG")?;
    let logger = Logger::new(config)?;
    logger.in_scope(|| tracing::info!(event = "app.started", "Aplicação iniciada"));
    logger.shutdown()
}
```

O desenvolvimento exige Rust 1.92 ou superior. No clone, execute
`cargo test --workspace --all-features --locked --jobs 5`. Para compilar a
documentação, instale `docs/requirements.txt` com Python 3.12 e execute
`bash .github/scripts/build-docs.sh`.

- [Guia de configuração](docs/guide/configuracao.md)
- [Integração e migração](docs/guide/integracao.md)
- [Segurança e diagnóstico](docs/guide/seguranca.md)
- [Referência de API e formato](docs/reference/api.md)
- [Auditoria e plano](docs/development/auditoria.md)
- [Changelog](CHANGELOG.md)

O repositório é privado. A licença desta biblioteca ainda não foi definida
pelo mantenedor. O manifesto mantém a publicação no registro Cargo desativada.
