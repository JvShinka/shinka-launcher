# Histórico de versões

As versões seguem o formato maior.menor.correção. O launcher, o motor e o formato das configurações têm números próprios: veja [docs/VERSOES.md](docs/VERSOES.md).

## 1.6.3

- **Frame generation no render nativo**: o Shinka mostrava 2x e o jogo abria sem criar quadro nenhum. Acontecia quando a opção tinha ficado desligada no arquivo do jogo: ela continuava desligada, sem aviso. Agora vale o que aparece no launcher, toda vez que o jogo abre. Em uma RTX 5070, na cena de teste, foram 72 quadros na tela com 36 reais.
- Os motores são os mesmos da 1.6.2.

## 1.6.2

### Novo
- **Predefinição "Imagem estável"**: sem opções experimentais, para quem vê a imagem piscar.
- **Mods de verdade na página Mods**: importar arquivo, pasta ou ZIP, ligar, desligar e excluir, nos dois motores. No motor normal dá para instalar o VISE, feito por terceiros.
- **Jogos salvos**: voltar a uma cópia e importar de uma pasta ou de um ZIP. Os seus sempre ganham uma cópia antes.
- **Aba RT em Gráficos**: todas as opções de ray tracing em um lugar só, com três que antes não apareciam: modelo da Reconstrução de Raios, cantos escuros com ray tracing e luz indireta estável.
- **Pedestres e carros**: no render nativo dá para pedir menos gente e menos carros na rua.

### Melhorou
- O jogo começa direto: a animação do INICIAR saiu.
- Saíram opções que não ajudavam ou que pioravam o jogo.
- **Render nativo com a geração de quadros desligada**: cerca de 5% mais FPS, com a mesma qualidade (39 para 41 em uma cena parada, à noite, em uma RTX 5070). Com a geração ligada, nada muda.
- **Render nativo**: a conta da luz indireta ficou cerca de 5% mais rápida, com a imagem idêntica. No total, menos de 1 FPS.
- **Predefinição Series S**: DLSS em Qualidade e Reconstrução de Raios ligada, no lugar de Equilibrado e desligada. Em uma RTX 5070, a luz tremeu cerca de um quarto menos em uma cena parada, e o FPS caiu de 54 para 47 a 49.
- **O recomendado já vem ligado em qualquer PC**: Reconstrução de Raios em todas as predefinições, também em Desempenho e PC básico (só em placas RTX, e com menos FPS: em uma RTX 5070, cerca de um décimo). A sugestão do Shinka para o seu PC também já vem marcada.
- **Render nativo**: a fila paralela da placa e o sombreado em blocos agora ficam desligados até você escolher. Com a fila ligada, luz e sombra piscaram em um teste. Ela dava cerca de 15% mais FPS.
- As predefinições não ligam mais a fila paralela da placa nem o sombreado em blocos. Os dois agora ficam desligados no motor normal até você escolher.

### Corrigido
Estas correções miram as causas mais prováveis de luz, sombra e textura piscando. Ainda falta confirmar no jogo.
- O ruído da luz e das folhas não se repete mais a cada 8 ou 32 quadros.
- A memória de luz do jogo é limpa quando deve, para não sobrar luz antiga.
- O motor normal não desenha mais parte da luz em uma fila separada, que podia chegar fora de hora.
- No render nativo, a luz das superfícies fica estável por padrão. Custa alguns quadros.
- O jogo podia fechar sozinho quando acabavam as vagas internas de trabalho. Agora ele espera uma vaga.
- O launcher dizia "Pronto para jogar" mesmo sem as texturas na pasta. Agora ele avisa, leva você para a preparação e lembra onde está o jogo.
- Na primeira vez, um aviso podia cobrir o botão Continuar.
- **Objetos sumiam dos reflexos e das sombras ao dirigir**: a lista de objetos distantes do ray tracing tinha 64 lugares e enchia. Agora tem 256, nos dois motores. No motor normal, no mesmo trecho de estrada, os objetos perdidos caíram de 1.222 para 0, sem perder FPS. No render nativo a mudança também está ligada e não custa FPS, mas a melhora na imagem ainda falta medir.
- **Objetos distantes no render nativo** aparecem e trocam de modelo aos poucos, no lugar de um salto. O ganho ainda não foi confirmado em medição.
- **O medidor da placa de vídeo no painel do jogo** mostrava só a temperatura. Agora tem barra e porcentagem.
- **"Sem limite" de quadros no render nativo** virava um limite de 60, e 30 ou 40 também. Agora vale o que você escolher.

### Ainda com defeito
- Sombras, prédios e árvores ainda podem piscar em algumas cenas.
- Quem usava uma predefinição pode vê-la como "Personalizado": é só escolher de novo.

## 1.6.1

### Novo
- **Procura atualização ao abrir**: o Shinka vê sozinho se saiu uma versão nova e pergunta se você quer atualizar. Com o seu sim, ele baixa, confere, instala e abre de novo. Ajustes e jogos salvos ficam como estão. Dá para desligar em Jogo, Instalação, no quadro Privacidade.
- **Quando o render nativo não abre, o Shinka diz o motivo**, o que dá para fazer e oferece abrir com o motor normal.

### Melhorou
- **Asfalto molhado com menos grão e menos manchas** no motor normal com DLSS Ray Reconstruction: o modelo D agora é o padrão nos dois motores. Quem já escolheu outro modelo continua com ele.

### Ainda com defeito
- Sombras, prédios e árvores podem piscar, e o render nativo ainda mostra texturas erradas em algumas cenas.

## 1.6.0

### Novo
- **Primeira vez mais completa**: uma etapa nova mostra o espaço livre, quanto o jogo e os shaders vão ocupar e quanto vai sobrar. Nela também dá para escolher o motor e a pasta dos shaders (a do Shinka é o padrão).
- **Reaproveita shaders que já estão no PC**: o Shinka procura, diz se achou e deixa escolher entre reaproveitar e refazer. A outra instalação só é lida.
- **Jogar ou ir para as configurações**: depois da predefinição, a preparação pode terminar no jogo ou direto no launcher.
- **Velocidade do disco na preparação**: mostra se está lendo ou escrevendo, a velocidade de cada um, quantos GB já escreveu e quanto falta. Nos downloads, a velocidade e o que falta.
- **Instala sozinho o que falta**: a aba Instalação, em Diagnóstico, e a primeira vez mostram só o que precisa entrar ou atualizar: DLSS com Frame Generation, DirectX, Visual C++ e o driver da NVIDIA ou da AMD. Um clique baixa da fonte oficial, confere e instala. Em RTX 20 e 30, entra também o desbloqueio de terceiros do Frame Generation.
- **DLSS 5 com o seu arquivo**: a NVIDIA não publica o arquivo para download. Quem já tem escolhe a pasta, e o Shinka confere a assinatura da NVIDIA e põe no lugar.
- **Downloads mais rápidos**: arquivos grandes vêm em várias conexões e continuam de onde pararam se uma cair.
- **Salvar com o jogo aberto**: no motor normal, o que dá para mudar na hora muda na hora. O resto fica na fila e entra quando o jogo fecha.
- **Tela Montando shaders nova**, com as cores do pôr do sol na barra.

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
