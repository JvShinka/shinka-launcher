# Privacidade do Shinka Launcher

O Shinka não tem conta, não tem anúncios e não envia estatísticas. Esta página diz o que ele lê, o que guarda e quando usa a internet.

## O que ele lê neste PC

- Placa de vídeo, driver, processador, memória, disco, tela, Windows e estado de energia, para dizer se o jogo pode abrir e sugerir gráficos.
- A pasta do jogo que você escolheu. A cópia original é só lida.
- O registro que o próprio jogo grava, para mostrar o desempenho da última partida.
- Os contadores do Windows, uma vez por segundo durante a partida, só se você ligar a **Medição detalhada**.
- Outras pastas, à procura de jogos salvos, só se você clicar em procurar.

## O que ele guarda, só neste PC

- Preferências, histórico de desempenho e relatórios. Ficam na pasta `launcher`, dentro da pasta do Shinka. Sem o pacote completo, ficam em `%LOCALAPPDATA%\ShinkaLauncher`.
- Cópias das configurações, antes de cada mudança, na pasta do jogo preparado.
- No registro do Windows, ao iniciar o jogo: o pedido da placa mais forte para o executável (`HKCU\Software\Microsoft\DirectX\UserGpuPreferences`), sem trocar uma escolha que você já fez, e o cadastro do jogo no Modo de Jogo (`HKCU\System\GameConfigStore\Children\LmbLauncher-…`).

## Quando ele usa a internet

Só quando você clica.

| Clique | Para onde vai | O que recebe |
|---|---|---|
| Procurar atualizações | `api.github.com` | A lista de versões publicadas |
| Baixar um componente | `github.com`, `raw.githubusercontent.com` ou `aka.ms` | O arquivo do fabricante, conferido antes de usar |
| Abrir uma página oficial | O seu navegador | A página do fabricante |

Como em qualquer acesso à internet, esses sites veem o seu endereço IP e o nome do programa. O Shinka não manda dados do PC, do jogo nem dos seus jogos salvos.

Sem internet, tudo funciona, menos a tabela acima.

## O relatório de diagnóstico

Só é criado quando você pede e fica no seu PC. Nome de usuário e pastas são trocados por palavras neutras. Leia o arquivo antes de entregar a alguém.

## Como remover

1. Copie os seus jogos salvos, se quiser guardá-los. Eles ficam na pasta `data` do jogo preparado.
2. Apague a pasta do Shinka. Ele não instala serviço nem tarefa agendada.
3. Apague `%LOCALAPPDATA%\ShinkaLauncher`, se existir.
4. Se quiser, apague as duas entradas do registro citadas acima. Elas não fazem nada sem o jogo.
