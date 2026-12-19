# Segurança e diagnóstico

Em todos os níveis, registre apenas dados necessários para diagnosticar a
operação. Campos de nomes conhecidos, como `password`, `token`,
`authorization`, `api_key` e `private_key`, são substituídos antes que seu
valor seja formatado. A aplicação pode registrar nomes extras em
`Config::redact_fields` e usar `%Sensitive` no lugar de um valor. Nenhum
destino padrão envia telemetria externa.

A redação por nome tem escopo exato. Ela não detecta automaticamente
segredos em mensagens, valores agregados, erros, backtraces ou campos de
outros nomes. Evite interpolar conteúdo de documento, clipboard, ambiente,
comandos, bytes do terminal ou URLs com parâmetros privados. Use categorias
estáveis para erros desconhecidos. `ErrorChain` serve para causas cujo
`Display` foi revisado pela aplicação.

O coletor escapa caracteres de controle, separadores Unicode de linha e
marcas bidirecionais nos valores capturados; texto e JSON ocupam uma linha
por evento bem-sucedido. Valores formatados, campos e profundidade do
contexto têm limites. Os destinos recebem bytes serializados e podem
reportar falhas. Uma falha parcial de I/O, encerramento forçado do processo
ou perda de energia pode deixar o último registro incompleto.

No Unix, os arquivos e a trava são criados em modo `0600` ou mais restritivo
conforme o umask. O coletor recusa arquivos públicos, links simbólicos no
componente final, hard links de arquivos ativos, arquivos especiais e um
pai gravável por grupo ou outros. A aplicação controla a hierarquia dos
diretórios e o namespace reservado. Em outros sistemas, a privacidade
depende também das ACLs configuradas pelo aplicativo; somente o Linux foi
validado neste ciclo.

A feature `panic-hook` registra um evento mínimo quando o logger usa fila.
`PanicOptions::backtrace` é uma opção explícita e pode incluir nomes de
símbolos e caminhos de compilação. O evento do coletor omite o payload.
O hook anterior é chamado e continua responsável pelo próprio conteúdo.
Em saturação ou durante uma falha no pipeline, o hook prioriza o
encerramento normal da aplicação e contabiliza a perda quando possível.

O diagnóstico interno expõe contadores e o último erro de destino por
categoria, posição e código do sistema operacional. A aplicação decide
como apresentar esse diagnóstico. Consulte os contadores de saturação,
recursão, fila fechada e I/O. A entrega em fila perde registros ainda não
drenados se o processo for interrompido. Um writer que bloqueia
indefinidamente também pode impedir flush e encerramento ordenado.
