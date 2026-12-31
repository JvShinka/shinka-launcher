# Números de versão

| Número | Onde é escrito | Quando muda |
|---|---|---|
| Shinka Launcher | `launcher/apps/shinka-launcher/Cargo.toml` | A cada versão publicada, no formato SemVer: maior quando algo deixa de funcionar como antes, menor com recurso novo, correção com conserto |
| Motor normal | O número do pacote de motor, como `0.9.1` | Quando o motor muda. O launcher usa esse número para saber se é compatível |
| Render nativo | O arquivo de atribuição do próprio motor | Quando ele muda |
| Preferências do Shinka | Campo `schema` em `shinka.json` | Só quando o formato antigo não pode mais ser lido |

A versão do launcher é escrita só no `Cargo.toml`. A janela, as propriedades do arquivo no Windows, o identificador usado na rede e o nome do pacote saem dela. O teste `version_tests` falha se o histórico de versões ou algum texto disser outro número.
