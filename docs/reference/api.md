# Referência

```{raw} html
<p><a href="../rustdoc/rats_logging/index.html">Abrir a referência Rustdoc completa</a>.</p>
```

| API | Contrato |
| --- | --- |
| `Config`, `Targets`, `LevelFilter` | Perfil da aplicação, regras de target e ambiente opcional. |
| `Logger::new`, `in_scope`, `dispatch`, `install_global` | Construção validada. A instalação global é separada e única. |
| `Destination`, `Format`, `FilePolicy` | Destinos explícitos e formato de uma linha por registro. |
| `Delivery`, `Backpressure` | Entrega síncrona ou fila limitada. Fila cheia pode bloquear ou descartar o evento novo. |
| `flush`, `shutdown`, `stats` | Barreira de flush, drenagem com desacoplamento dos produtores e diagnóstico da entrega. |
| `Error`, `Failure`, `FailureStage`, `Stats` | Falhas tipadas e contadores por instância. |
| `Sensitive`, `ErrorChain` | Redação explícita e apresentação de causas revisadas. |
| `install_log_bridge`, `PanicOptions` | Integrações optativas, cada uma protegida pela sua feature. |

## Registro JSON

O objeto contém `timestamp` em UTC/RFC 3339, `level`, `application`,
`target`, `message`, `fields` e `spans`. `session_id` e `operation_id`
aparecem quando presentes. Seus valores vêm do evento, do span mais
próximo ou, para a sessão, da configuração. O target padrão do tracing
identifica o módulo; targets explícitos representam componentes escolhidos
pela aplicação. Use `event`, `error_kind`, `recoverable` e nomes de campos
estáveis conforme o catálogo do consumidor.

Campos booleanos e números convencionais preservam seus tipos. Outros
valores usam representação textual. Cada span contém `name`, `fields` e
`elapsed_ms`, medido monotonicamente desde sua criação até o evento,
incluindo intervalos entre polls. Os oito spans mais próximos são
serializados do mais antigo ao mais recente. Há até 16 campos regulares
por registro ou span, além de chaves de correlação, com até 1 KiB por
valor formatado. O exemplo abaixo omite contexto opcional.

```json
{"timestamp":"2026-12-19T15:00:00Z","level":"INFO","application":"rats-example","target":"rats_example::io","message":"Operação concluída","fields":{"event":"file.read","bytes":300},"spans":[]}
```

`flush` solicita persistência ao sistema operacional para arquivos e pode
retornar falhas de destino anteriores, ainda presentes nas estatísticas.
`shutdown` pode ser chamado novamente e mantém o resultado anterior.
`accepted` mede entrada no pipeline, inclusive quando um destino vier
a falhar depois. A contagem por estágio de I/O mede falhas por destino.
