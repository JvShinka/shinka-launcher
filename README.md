# Shinka Launcher

Launcher leve para Windows, escrito em Rust, para instalações do [LarpMoreBetter](https://github.com/larp-more-better/larp-more-better).

## O que ele faz

- Lê o PC em que está: processador AMD ou Intel, placa NVIDIA, AMD ou Intel, memória, disco, Windows e tela.
- Mostra o que está faltando: versão do driver de vídeo, pacote de chipset, bibliotecas e requisitos do motor.
- Aponta a página oficial do fabricante. Não instala nem altera drivers e não diz se há versão mais nova.
- Sugere gráficos para o seu PC e explica o motivo.
- Mede as suas partidas e compara antes e depois de uma mudança.
- Não envia dados do PC. Só usa a internet quando você clica em procurar atualizações, baixar um componente ou abrir uma página. Veja [PRIVACIDADE.md](PRIVACIDADE.md).

## Requisitos

Windows 10 22H2 ou 11 de 64 bits, placa com Direct3D 12 e uma instalação do LarpMoreBetter. O jogo não acompanha este projeto: use a sua própria cópia.

O programa foi testado em poucos PCs. Pode não funcionar em todos.

O executável não tem assinatura digital, então o Windows pode avisar que não conhece o autor. Confira o SHA-256 da página de versões e não desligue o antivírus. Veja [SECURITY.md](SECURITY.md).

## Como usar

1. Baixe o ZIP na [página de versões](https://github.com/JvShinka/shinka-launcher/releases), compare o SHA-256 e extraia tudo para uma pasta sua.
2. Abra o `ShinkaLauncher.exe` e escolha a pasta do jogo já preparado, a que tem o `ShinkaJogo.exe` ou o `larp.exe`.
3. Em **Otimizar**, veja a recomendação para o seu PC. Nada muda até você clicar em aplicar, e toda mudança pode ser desfeita.
4. Clique em **INICIAR**, na página inicial.

- **Jogos salvos**: a página **Jogo > Salvos** importa de outras instalações. O arquivo de origem nunca é alterado, e o destino ganha uma cópia de segurança antes.
- **Dois motores**: algumas instalações trazem o motor normal e o render nativo. As opções experimentais só valem no motor normal. Não há medição que prove que um seja sempre mais rápido.
- **Atualizar**: feche o launcher e troque o `ShinkaLauncher.exe`. Configurações e jogos salvos continuam.
- **Remover**: os passos estão em [PRIVACIDADE.md](PRIVACIDADE.md).

## Problemas comuns

| O que aparece | O que fazer |
|---|---|
| O Windows diz que não conhece o autor | O programa ainda não tem assinatura. Confira o SHA-256 antes de abrir |
| "Escolha uma instalação primeiro" | Clique em **Escolher pasta** e aponte a pasta do jogo preparado |
| "Um arquivo do motor foi trocado depois da preparação" | Prepare o jogo de novo ou volte à versão anterior |
| O jogo não abriu | Abra **Diagnóstico**. **Criar relatório de erros** salva um arquivo neste PC, sem o seu nome nem as suas pastas. Leia antes de enviar a alguém |

## Compilar

Precisa do Rust 1.98.1, do Visual Studio 2022 Build Tools (C++) e do Windows SDK.

```powershell
cargo build --release --locked --manifest-path launcher/Cargo.toml -p shinka-launcher
```

## Licença e créditos

GPL-3.0 (arquivo [LICENSE](LICENSE)). Baseado no LarpMoreBetter e no larp-frontier; veja [CREDITS.md](CREDITS.md), [THIRD-PARTY.txt](THIRD-PARTY.txt) e [NOTICE](NOTICE).

Projeto independente, sem vínculo com os donos de qualquer jogo, console ou marca. Não inclui arquivos de jogo.

## Pouca memória

Com a variável de ambiente `SHINKA_RENDERER=soft` a janela é desenhada pelo processador. Em um teste na versão 1.4.1 caiu de cerca de 135 MB para 75 MB de RAM. A fluidez nesse modo não foi medida.
