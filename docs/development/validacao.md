# Desenvolvimento e validação

Use uma branch dedicada em worktree e abra o PR para `develop`. O autor
revisa o diff final e verifica os checks **Rust checks** e **Sphinx and
Rustdoc**. A política de aprovação é de zero revisores de terceiros.

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets --all-features --locked --jobs 5
cargo clippy --workspace --all-targets --all-features --locked --jobs 5 -- -D warnings
cargo test --workspace --all-features --locked --jobs 5
cargo test --workspace --no-default-features --locked --jobs 5
cargo doc --workspace --all-features --no-deps --locked --jobs 5
cargo bench --bench delivery --all-features --locked --jobs 5
python -m pip install -r docs/requirements.txt
bash .github/scripts/build-docs.sh docs/_build/html
```

O CI testa também as seis combinações parciais de features. O benchmark roda
em perfil otimizado, com um destino em memória que descarta os bytes e sem
medição de disco. Compara filtragem, serialização texto/JSON e entrega
enfileirada. `RATS_BENCH_EVENTS` modifica o número de tentativas.

## Publicação

O workflow documental gera artefato em PR com Sphinx e Rustdoc. Em
`develop`, o workflow de Pages prepara a documentação de desenvolvimento e
as versões oficiais publicadas a partir de tags estáveis pertencentes à
`main`. O workflow de release publica a tag semântica e o changelog no
GitHub somente para a promoção em `main`, com reexecução idempotente. A
biblioteca carece de um pacote de distribuição separado nesta fase.

A versão 0.1.0 aguarda os requisitos de integração. A auditoria registra os
retornos da API de proteção e Pages e o resultado da consulta à
infraestrutura compartilhada. A configuração de Pages e o nível de
visibilidade da documentação dependem das permissões e do plano da
organização. As ações de CI e documentação são locais ao repositório até a
infraestrutura comum estar acessível.

## Medição local em 19/12/2026

Uma rodada otimizada no Linux, com Rust 1.100.1 e 50.000 tentativas por
cenário, mediu o tempo médio por tentativa até a drenagem do pipeline.

| Cenário | ns/tentativa | Aceitos | Perdidos após aceitação ou por saturação |
| --- | ---: | ---: | ---: |
| Filtrado | 3 | 0 | 0 |
| Texto inline | 1.327 | 50.000 | 0 |
| JSON inline | 1.250 | 50.000 | 0 |
| JSON com fila de 1.024 registros e backpressure bloqueante | 5.402 | 50.000 | 0 |

No cenário de fila, a submissão tomou em média 5.385 ns por tentativa. Os
resultados medem um destino que descarta os bytes e variam com CPU, carga e
escalonamento. A passagem de tamanho, retenção e compressão usa testes
funcionais de disco.
