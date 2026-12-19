# Arquitetura e decisões

Em 19/12/2026 foi implementado um crate com quatro módulos internos. A API
pública fica na raiz. O módulo `config` valida contratos fornecidos pelo
aplicativo. `event` adapta metadados, campos e contexto de spans para um
registro. `pipeline` entrega aos destinos e oferece a barreira de flush.
`storage` implementa persistência, rotação e retenção quando solicitadas.

As decisões de implementação reforçam a separação aprovada em 18/12/2026.

| Decisão | Justificativa técnica |
| --- | --- |
| Instrumentação com `tracing` e registro de spans de `tracing-subscriber`. | Captura eventos estruturados e herda os contratos do ecossistema Rust, incluindo instrumentação assíncrona e propagação explícita entre executores. |
| Uma camada própria sobre o registry. | Redige valores antes da formatação, conserva metadados e produz o mesmo contrato para texto e JSON. `serde` e `serde_json` cuidam da serialização. |
| Avaliado `tracing-appender`; entrega e arquivos implementados no crate. | A aplicação precisa combinar limite por tamanho com rotação diária, persistência explícita, permissões Unix e erros de escrita observáveis por destino. A fila limitada usa canais da biblioteca padrão. |
| `time`, `thiserror` e flags Unix de `libc`. | Timestamps RFC 3339, erros públicos tipados e abertura segura do componente final do caminho no Linux. O crate não usa blocos unsafe. |
| `tracing-log`, `flate2` e `tempfile` atrás de features. | Ponte para chamadores legados e compressão com gravação temporária antes de publicar o arquivo gzip. |
| Sinks pertencem à instância e a saída é escolhida pela aplicação. | Evita acoplamento com rats-config, runtime, GUI e terminais. A mesma API atende a múltiplas instâncias, com um único dispatcher global opcional. |

Uma escrita com fila aceita eventos em FIFO conforme adquire a trava de
entrada. O worker único serializa cada formato usado e escreve para todos
os destinos correspondentes. `flush` envia uma barreira e espera confirmação.
`shutdown` fecha a entrada e aguarda a drenagem. Chamadas explícitas de
controle durante callbacks de escrita retornam um erro de recursão.

O contrato de operações da biblioteca deixa a política de volume, nível,
armazenamento e verificação de cobertura com a aplicação. O workspace usa
a toolchain mínima da família rats e conserva `Cargo.lock` para CI e
reprodução.
