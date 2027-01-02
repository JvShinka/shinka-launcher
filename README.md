# Shinka Launcher

Prepara e abre no PC a sua cópia do jogo. O pacote é completo e portátil: traz o launcher, dois motores Direct3D 12 e as bibliotecas de vídeo. Só falta a pasta do jogo, que o Shinka procura sozinho.

## O que ele faz

- Acha a pasta do jogo sozinho, ou avisa que não encontrou e deixa você escolher.
- Prepara o jogo na pasta do Shinka. A pasta original só é lida.
- Lê o PC em que está: processador AMD ou Intel, placa NVIDIA, AMD ou Intel, memória, disco, Windows e tela.
- Mostra o que está faltando: versão do driver de vídeo, pacote de chipset, bibliotecas e requisitos do motor.
- Instala e atualiza o que falta, quando você pede: DLSS, DirectX, Visual C++ e o driver da NVIDIA, da AMD ou da Intel, direto do fabricante.
- Sugere gráficos para o seu PC e explica o motivo.
- Mede as suas partidas e compara antes e depois de uma mudança.
- Não envia dados do PC. Usa a internet para ver, ao abrir, se saiu uma versão nova do Shinka (dá para desligar), para perguntar ao fabricante qual é o driver mais novo da sua placa e quando você clica em instalar ou abrir uma página. Veja [PRIVACIDADE.md](PRIVACIDADE.md).

## Requisitos

Windows 10 22H2 ou 11 de 64 bits, processador com AVX2, placa com Direct3D 12 e cerca de 80 GB livres. O jogo não acompanha este projeto: use a sua própria cópia, com o `game_scarlett_master.exe` e os arquivos `.rpf`.

O programa foi testado em poucos PCs. Pode não funcionar em todos.

O executável não tem assinatura digital, então o Windows pode avisar que não conhece o autor. Confira o SHA-256 da página de versões e não desligue o antivírus. Veja [SECURITY.md](SECURITY.md).

## Como usar

1. Baixe o ZIP na [página de versões](https://github.com/JvShinka/shinka-launcher/releases), compare o SHA-256 e extraia tudo para uma pasta sua, em um disco com espaço.
2. Abra o `ShinkaLauncher.exe`. Ele procura o jogo, pergunta se você quer trazer jogos salvos e sugere os gráficos.
3. Espere a preparação. Ela só acontece na primeira vez, e a tela mostra o andamento.
4. Depois disso, é só clicar em **INICIAR**. Em **Otimizar** há a recomendação para o seu PC, e toda mudança pode ser desfeita.

Não apague nem mude de lugar a pasta original: o jogo continua usando os arquivos dela. Se ela mudar, o Shinka avisa e procura de novo.

- **Jogos salvos**: a página **Jogo > Salvos** faz cópias, volta a uma cópia e importa de uma pasta ou de um ZIP. A origem nunca é alterada, e os seus ganham uma cópia antes. Cada motor tem os seus.
- **Mods**: a página **Mods** importa arquivo, pasta ou ZIP, liga, desliga e exclui. O render nativo usa `.asi` e `.dll`. No motor normal dá para instalar também o VISE, de terceiros.
- **Dois motores**: o pacote traz o motor normal e o render nativo. As opções experimentais só valem no motor normal. Não há medição que prove que um seja sempre mais rápido.
- **DLSS (placas NVIDIA RTX)**: não vem no pacote. O Shinka [baixa e instala](#dlss).
- **Atualizar**: ao abrir, o Shinka avisa se saiu uma versão nova e pergunta se quer atualizar. Com o seu sim, ele baixa, confere, instala e abre de novo. Da 1.6.0 ou anterior, feche o launcher e extraia o ZIP novo por cima da pasta antiga. Configurações e jogos salvos continuam.
- **Remover**: os passos estão em [PRIVACIDADE.md](PRIVACIDADE.md).

## DLSS

O DLSS não vem no pacote. Na primeira vez, ou em **Diagnóstico > Instalação**, o Shinka baixa direto da NVIDIA (263 MB), confere cada arquivo pelo SHA-256 e pela assinatura e põe no lugar. Sem ele o jogo abre do mesmo jeito, com FSR.

Se preferir baixar por conta própria, pegue o `streamline-sdk-v2.14.16.zip` na [página da NVIDIA](https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.16) e use **Diagnóstico > Componentes > Trazer arquivos > Já baixei**.

## Problemas comuns

| O que aparece | O que fazer |
|---|---|
| O Windows diz que não conhece o autor | O programa ainda não tem assinatura. Confira o SHA-256 antes de abrir |
| "Não encontrei o jogo" | Ligue o disco onde ele está e clique em **Procurar**, ou escolha a pasta que tem o `game_scarlett_master.exe` |
| "Falta baixar o DLSS" | O jogo funciona com FSR. Para usar o DLSS, clique em **Baixar agora** |
| "Faltam arquivos do Shinka" | Extraia o ZIP inteiro, e não só o `ShinkaLauncher.exe` |
| "Um arquivo do motor foi trocado depois da preparação" | Prepare o jogo de novo ou volte à versão anterior |
| O jogo não abriu | Abra **Diagnóstico**. **Criar relatório de erros** salva um arquivo neste PC, sem o seu nome nem as suas pastas. Leia antes de enviar a alguém |

## Compilar

Precisa do Rust 1.98.1, do Visual Studio 2022 Build Tools (C++) e do Windows SDK.

```powershell
cargo build --release --locked --manifest-path launcher/Cargo.toml -p shinka-launcher
```

Este repositório tem o código do launcher. O dos motores e das ferramentas acompanha cada versão, no arquivo de código-fonte, com os scripts de compilação.

## Licença e créditos

GPL-3.0 (arquivo [LICENSE](LICENSE)). Os projetos em que o Shinka se baseia estão em [CREDITS.md](CREDITS.md). As bibliotecas estão em [THIRD-PARTY.txt](THIRD-PARTY.txt) e o aviso legal em [NOTICE](NOTICE).

Projeto independente, sem vínculo com os donos de qualquer jogo, console ou marca. Não inclui arquivos de jogo.

## Pouca memória

Com a variável de ambiente `SHINKA_RENDERER=soft` a janela é desenhada pelo processador. Em um teste na versão 1.4.1 caiu de cerca de 135 MB para 75 MB de RAM. A fluidez nesse modo não foi medida.
