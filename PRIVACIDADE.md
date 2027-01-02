# Privacidade do Shinka Launcher

O Shinka não tem conta, não tem anúncios e não envia estatísticas. Esta página diz o que ele lê, o que guarda e quando usa a internet.

## A pergunta sobre dados de diagnóstico

Ao abrir pela primeira vez, o Shinka pergunta se você quer ajudar com dados de diagnóstico. Enquanto você não responde, vale o **Não**. Dá para mudar em **Jogo**, **Instalação**, no quadro **Privacidade**.

| | Sim | Não |
|---|---|---|
| Registro de uso do launcher | Gravado neste PC | Não é gravado |
| Desempenho das partidas (FPS, memória, configuração) | Gravado neste PC | Não é gravado nem lido depois da partida |
| Medição detalhada, uma vez por segundo | Só se você ligar | Desligada |
| Registro do jogo | Completo, com um relatório de quadros a cada poucos segundos | Só avisos e erros |
| Envio ao desenvolvedor | Só quando você anexa o relatório | Não há |

Nas duas respostas continuam guardados neste PC, porque o launcher precisa deles para funcionar: as preferências, as cópias das configurações, o resultado da última verificação do PC e o motivo de o jogo não ter aberto. Responder **Não** não apaga o que já foi gravado: o botão **Abrir pasta dos dados** mostra onde está.

## O que ele lê neste PC

- Placa de vídeo, driver, processador, memória, disco, tela, Windows e estado de energia, para dizer se o jogo pode abrir e sugerir gráficos.
- Os nomes das pastas dos seus discos, à procura do `game_scarlett_master.exe`, na primeira vez e quando você clica em procurar. Nada disso é gravado nem enviado.
- A pasta do jogo que você confirmou. A cópia original é só lida.
- O registro que o próprio jogo grava, para mostrar o desempenho da última partida, se você respondeu **Sim**.
- Os contadores do Windows, uma vez por segundo durante a partida, só se você ligar a **Medição detalhada**.
- Outras pastas, à procura de jogos salvos, só se você clicar em procurar.

## O que ele guarda, só neste PC

- Preferências e relatórios que você pede e, com **Sim**, o registro de uso e o histórico de desempenho. Ficam na pasta `launcher`, dentro da pasta do Shinka. Sem o pacote completo, ficam em `%LOCALAPPDATA%\ShinkaLauncher`.
- Cópias das configurações, antes de cada mudança, na pasta do jogo preparado.
- No registro do Windows, ao iniciar o jogo: o pedido da placa mais forte para o executável (`HKCU\Software\Microsoft\DirectX\UserGpuPreferences`), sem trocar uma escolha que você já fez, e o cadastro do jogo no Modo de Jogo (`HKCU\System\GameConfigStore\Children\LmbLauncher-…`).
- Nas placas NVIDIA, o render nativo cria no driver um perfil só para ele, chamado `Tequila`, e pede pelo menos 1 GB de memória para shaders, para evitar travamentos. O perfil não muda outros jogos e continua lá se você apagar o Shinka.

## Quando ele usa a internet

Quando você clica, e em dois casos sem clique: ao abrir o launcher, para saber se saiu uma versão nova do Shinka, e na primeira vez e ao abrir **Diagnóstico > Instalação**, para saber qual é o driver mais novo. A procura ao abrir pode ser desligada em **Jogo > Instalação**, no quadro Privacidade.

| Clique | Para onde vai | O que recebe |
|---|---|---|
| Procurar atualizações (sem clique ao abrir) | `api.github.com` | A lista de versões publicadas |
| Atualizar agora | `github.com` | O pacote novo do Shinka, conferido antes de instalar |
| Instalar ou baixar | `github.com`, `api.nuget.org`, `aka.ms` e os sites de driver da NVIDIA, da AMD ou da Intel | O arquivo do fabricante, conferido antes de usar |
| Instalar ou atualizar o VISE | `github.com` | O arquivo do autor do VISE, conferido antes de usar |
| Ver o driver mais novo (sem clique) | O site do fabricante da sua placa. A NVIDIA recebe o modelo da placa e a versão do Windows, como na página de drivers dela | O número da versão e o endereço do instalador |
| Abrir uma página oficial | O seu navegador | A página do fabricante |
| Enviar ao desenvolvedor e Abrir a página | O seu navegador, em `github.com` | Uma página em branco. O Shinka não preenche nem anexa nada |

Como em qualquer acesso à internet, esses sites veem o seu endereço IP e o nome do programa. Fora o modelo da placa e a versão do Windows na consulta à NVIDIA, o Shinka não manda dados do PC, do jogo nem dos seus jogos salvos.

Sem internet, tudo funciona, menos a tabela acima.

## O relatório de diagnóstico

Só é criado quando você pede e fica no seu PC. Nome de usuário e pastas são trocados por palavras neutras. Leia o arquivo antes de entregar a alguém.

Para o desenvolvedor receber, você anexa o arquivo na página do projeto no GitHub. Essa página é pública e pede uma conta. Não existe envio automático.

## Como remover

1. Copie os seus jogos salvos, se quiser guardá-los. Os do motor normal ficam na pasta `data` do jogo preparado, e os do render nativo em `nativo\dados`.
2. Apague a pasta do Shinka. Ele não instala serviço nem tarefa agendada.
3. Apague `%LOCALAPPDATA%\ShinkaLauncher`, se existir.
4. Se quiser, apague as duas entradas do registro citadas acima. Elas não fazem nada sem o jogo.
