# Histórico de versões

As versões seguem o formato maior.menor.correção. O launcher, o motor e o formato das configurações têm números próprios: veja [docs/VERSOES.md](docs/VERSOES.md).

## 1.5.0

### Novo
- **Prontidão de desempenho**: tomada, bateria, economia de energia, modo e plano do Windows e a placa escolhida para o jogo. O que não dá para ler aparece como não verificado.
- **Recomendação para este PC**: leva em conta a memória e a geração da placa, a tela, a RAM e o processador, e explica o motivo.
- **SVPI (Shinka Visual Performance Intelligence)**: usa a última partida para sugerir mudanças pequenas, mede antes e depois e desfaz com um clique. Vem desligado.
- O início do jogo mostra a etapa real, com a contagem de shaders, e pode ser cancelado antes de o jogo abrir. Um clique duplo no INICIAR não abre dois jogos nem cancela o início.
- Página de privacidade, mapa de rede e lista de licenças.

### Melhorou
- Textos revistos em português, com um glossário único. Nomes internos saíram da tela.
- A primeira vez só procura jogos salvos nos discos quando você pede.
- Placas com menos de 9 GB recebem a sugestão de texturas menores, sem vir marcada.
- As opções experimentais têm nomes mais claros e avisam que só valem no motor normal.
- O launcher vira um ícone perto do relógio só depois que o jogo abriu.

### Corrigido
- Iniciar o jogo não troca mais a placa que você escolheu nas configurações do Windows.
- A janela preta não aparece mais ao abrir o render nativo.
- O render nativo respeita a qualidade Ultra junto com a Reconstrução de Raios.
- A versão mostrada vem de um lugar só.
- As recusas do motor na conferência dos arquivos aparecem em português.

### Limitações conhecidas
- O executável não tem assinatura digital.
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
