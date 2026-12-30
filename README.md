# Shinka Launcher

Launcher leve para Windows, escrito em Rust, para instalações do [LarpMoreBetter](https://github.com/larp-more-better/larp-more-better).

## O que ele faz

- Lê o PC em que está: processador AMD ou Intel, placa NVIDIA, AMD ou Intel, memória, disco, Windows e tela.
- Mostra o que está faltando: versão do driver de vídeo, pacote de chipset, bibliotecas e requisitos do motor.
- Aponta a página oficial do fabricante. Não instala nem altera drivers e não diz se há versão mais nova.
- Só lê o PC. Nada é enviado.

## Requisitos

Windows 10 22H2 ou 11 de 64 bits e uma instalação do LarpMoreBetter. O jogo não acompanha este projeto: use a sua própria cópia.

## Compilar

Precisa do Rust 1.98.1, do Visual Studio 2022 Build Tools (C++) e do Windows SDK.

```powershell
cargo build --release --locked --manifest-path launcher/Cargo.toml -p shinka-launcher
```

## Licença e créditos

GPL-3.0 (arquivo [LICENSE](LICENSE)). Baseado no LarpMoreBetter e no larp-frontier; veja [CREDITS.md](CREDITS.md) e [THIRD-PARTY.txt](THIRD-PARTY.txt).

Projeto independente, sem vínculo com os donos de qualquer jogo, console ou marca. Não inclui arquivos de jogo.

## Pouca memória

Com a variável de ambiente `SHINKA_RENDERER=soft` a janela é desenhada pelo processador. Em um teste na versão 1.4.1 caiu de cerca de 135 MB para 75 MB de RAM. A fluidez nesse modo não foi medida.
