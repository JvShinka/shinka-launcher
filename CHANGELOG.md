# Histórico de versões

As versões seguem o formato maior.menor.correção. O launcher, o motor e o formato das configurações têm números próprios: veja [docs/VERSOES.md](docs/VERSOES.md).

## 1.5.0

### Novo
- **O Shinka agora é independente e portátil**: o pacote traz o launcher, os dois motores, as ferramentas e as bibliotecas. Só é preciso ter a pasta do jogo.
- **Acha o jogo sozinho**: na primeira vez, procura a pasta do `game_scarlett_master.exe` nos discos. Se não encontrar, avisa e deixa escolher. Se a pasta mudar de lugar, avisa antes de iniciar e procura de novo.
- **Prontidão de desempenho**: tomada, bateria, economia de energia, modo e plano do Windows e a placa escolhida para o jogo. O que não dá para ler aparece como não verificado.
- **Recomendação para este PC**: leva em conta a memória e a geração da placa, a tela, a RAM e o processador, e explica o motivo.
- **SVPI (Shinka Visual Performance Intelligence)**: usa a última partida para sugerir mudanças pequenas, mede antes e depois e desfaz com um clique. Vem desligado.
- O início do jogo mostra a etapa real, com a contagem de shaders, e pode ser cancelado antes de o jogo abrir. Um clique duplo no INICIAR não abre dois jogos nem cancela o início.
- **Você decide sobre os dados**: na primeira vez, o Shinka pergunta se pode gravar dados de diagnóstico. Com **Não**, ou sem resposta, o launcher não grava uso nem desempenho, e o jogo anota só avisos e erros. Nada é enviado sozinho em nenhum caso.
- **O DLSS não vem no pacote**: cada pessoa baixa no site da NVIDIA. O launcher mostra o que baixar, confere o arquivo e põe no lugar. Até lá, o jogo usa FSR.
- Página de privacidade, mapa de rede e lista de licenças.

### Melhorou
- O tema **Oceano** é o padrão. Quem já usava o Shinka continua com o visual que tinha.
- Textos revistos em português, com um glossário único. Nomes internos saíram da tela.
- A primeira vez só procura jogos salvos nos discos quando você pede.
- Placas com menos de 9 GB recebem a sugestão de texturas menores, sem vir marcada.
- As opções experimentais têm nomes mais claros e avisam que só valem no motor normal.
- O launcher vira um ícone perto do relógio só depois que o jogo abriu.
- O motor normal abre cerca de 2 segundos mais rápido: a conferência dos arquivos preparados ficou mais curta, com o mesmo resultado.

### Corrigido
- Iniciar o jogo não troca mais a placa que você escolheu nas configurações do Windows.
- A janela preta não aparece mais ao abrir o render nativo.
- O render nativo respeita a qualidade Ultra junto com a Reconstrução de Raios.
- As predefinições mais leves (Series S, Desempenho e PC básico) agora valem por completo no render nativo. Antes, a Reconstrução de Raios e valores pesados de uma predefinição anterior podiam continuar ligados.
- O render nativo pula a vinheta antes do menu quando **Vídeos de abertura** está desligado. Antes, essa escolha só valia no motor normal.
- Bibliotecas de ZIP e de assinatura atualizadas, porque as versões antigas tinham falhas conhecidas. O Shinka não usava as partes afetadas.
- O render nativo não tenta mais forçar o Resizable BAR no driver da NVIDIA.
- Uma preparação interrompida continua mesmo com o disco mais cheio: as texturas já prontas não entram de novo na conta do espaço.
- A versão mostrada vem de um lugar só.
- As recusas do motor na conferência dos arquivos aparecem em português.

### Limitações conhecidas
- O executável não tem assinatura digital, e o Windows pode avisar que não conhece o autor. Confira o SHA-256 publicado com a versão.
- Leitores de tela ainda não leem a janela. O teclado funciona em todas as páginas.
- Testado em um PC, com placa NVIDIA. Nenhum ganho de FPS foi comprovado.

## 1.4.5
- Botão de solução em cada aviso e capa nova.

## 1.4.3
- Procurar atualizações consulta o GitHub, só quando você clica.

## 1.4.2
- Menos memória RAM.
- Pastas apagadas saem da lista de instalações.

## 1.4.1
- Primeira versão publicada.
