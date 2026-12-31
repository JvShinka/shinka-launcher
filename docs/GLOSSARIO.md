# Glossário da interface

Uma palavra por ideia, em todas as telas. O teste `core/words_tests.rs` confere as que não podem aparecer.

| Use | Para dizer | Não use |
| --- | --- | --- |
| motor | O programa que executa o jogo. Há dois: motor normal e render nativo. | runtime, engine |
| render nativo | O motor alternativo, em Direct3D 12 próprio. | renderer, native |
| preparação do jogo | O passo que monta a pasta a partir da sua cópia. | Native Setup, instalação nativa |
| instalação | A pasta pronta, com o ShinkaJogo.exe. | port, build |
| configurações | As escolhas gravadas. O nome do arquivo (lmb.toml) só aparece quando ele não pode ser lido. | config, settings |
| predefinição | Um conjunto pronto de opções gráficas. | preset, perfil gráfico |
| configuração recomendada | O que o Shinka sugere para este PC. Nunca entra sem confirmação. | otimização automática |
| memória de vídeo | A memória da própria placa. "VRAM" só entre parênteses ou em textos avançados. | memória da GPU |
| placa de vídeo | O componente. "GPU" só em nomes do Windows. | GPU, adaptador |
| processador | O componente. | CPU |
| shader | O programa que desenha a imagem. Plural: shaders. | sombreador |
| cache | Masculino: "o cache de shaders". | a cache |
| upscaling | A técnica de ampliar a imagem. "Upscaler" é o programa que faz isso. | reescalonamento |
| geração de quadros | Os quadros criados entre os reais. Nunca entram na conta de FPS. | frame generation, FG |
| quadros por segundo, FPS | FPS em números, por extenso em frases. | frames |
| painel de desempenho | O que mostra FPS dentro do jogo. | HUD, overlay |
| compatibilidade | Compatível, Compatível com ressalvas, Atenção, Bloqueio, Não verificado. | suportado, OK |

## Regras

- Nada é "seguro", "sem defeitos" ou "compatível com todos os PCs".
- O que não foi lido é "Não verificado" ou "não disponível", nunca "normal".
- Um ganho só é ganho depois de medido em partidas parecidas.
- Mensagem de erro: o que aconteceu, o que fazer e, no fim, "Detalhe:" com o texto técnico.
