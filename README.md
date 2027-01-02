# Shinka Launcher

Um launcher pra rodar no PC a cópia do jogo que você já tem. Você aponta a pasta (ou ele acha sozinho), ele prepara tudo e depois é só dar play.

![Tela de gráficos do Shinka na primeira vez](docs/tela.png)

Baixa aqui: **[última versão](https://github.com/JvShinka/shinka-launcher/releases/latest)**

Antes que perguntem: **o jogo não vem junto**. Tem que ser a sua cópia, com o `game_scarlett_master.exe` e os `.rpf`.

## Por que existe

Eu queria abrir, clicar em jogar e pronto, sem ficar caçando DLL, driver e arquivo de configuração. Aí foi virando isso aqui: ele olha o seu PC, fala o que tá faltando, baixa direto do fabricante se você deixar e sugere um gráfico que faz sentido pra sua placa.

Também dá pra medir o FPS das partidas e comparar antes e depois de mexer em alguma coisa. Ajuda bastante a descobrir se aquela opção milagrosa fez diferença mesmo.

## O que precisa

Windows 10 22H2 ou 11 (64 bits), processador com AVX2, placa com DirectX 12 e uns 80 GB livres.

Testei em poucos PCs, então pode dar ruim no seu. Se der, abre uma [issue](https://github.com/JvShinka/shinka-launcher/issues) e conta o que aconteceu.

## Como usa

1. Baixa o `Shinka-...-win64.zip` e extrai **tudo** numa pasta sua. Não abre de dentro do ZIP.
2. Abre o `ShinkaLauncher.exe` e vai respondendo o que ele perguntar.
3. Espera preparar. Demora, mas é só na primeira vez.
4. INICIAR.

Não apaga nem muda de lugar a pasta original do jogo. O Shinka não mexe em nada nela, mas continua lendo os arquivos de lá.

O Windows provavelmente vai reclamar que não conhece o autor. É porque o programa não tem assinatura digital. Confere o SHA-256 com o `SHA256SUMS.txt` da versão e não desliga o antivírus por causa disso. Tem mais em [SECURITY.md](SECURITY.md).

## Os dois motores

Vem o motor normal e o render nativo. Eu não consigo te dizer qual é o mais rápido, porque muda de PC pra PC. Testa os dois e fica com o que rodar melhor aí.

Os saves são separados por motor. Em **Jogo > Salvos** dá pra fazer cópia, voltar pra uma antiga ou importar de outro lugar. Ele sempre guarda uma cópia dos seus antes.

Mod também tem: a página **Mods** importa arquivo, pasta ou ZIP. No nativo vai `.asi` e `.dll`, e no normal dá pra instalar o VISE, que é de terceiros.

## DLSS

Não vem no pacote. Na primeira vez, ou depois em **Diagnóstico > Instalação**, o Shinka baixa direto da NVIDIA (263 MB) e confere os arquivos antes de usar. Sem ele o jogo abre igual, com FSR.

Se preferir fazer na mão: pega o `streamline-sdk-v2.14.16.zip` na [página da NVIDIA](https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.16) e usa **Diagnóstico > Componentes > Trazer arquivos > Já baixei**.

## Deu ruim?

**"Não encontrei o jogo"**: vê se o disco tá ligado e clica em **Procurar**, ou escolhe a pasta que tem o `game_scarlett_master.exe`.

**"Faltam arquivos do Shinka"**: você deve ter extraído só o `.exe`. Extrai o ZIP inteiro.

**"Um arquivo do motor foi trocado depois da preparação"**: prepara o jogo de novo ou volta pra versão anterior.

**O jogo não abriu**: vai em **Diagnóstico** e clica em **Criar relatório de erros**. O arquivo fica só no seu PC, sem seu nome nem suas pastas. Dá uma lida antes de mandar pra alguém.

**Sombra, prédio ou árvore piscando**: ainda acontece em algumas cenas. Tô atrás disso.

**PC com pouca memória**: abre com a variável `SHINKA_RENDERER=soft`. Num teste da 1.4.1 o launcher caiu de uns 135 MB pra 75 MB de RAM. Não medi se fica menos fluido.

## Atualizar e remover

Quando sai versão nova ele avisa ao abrir e pergunta se você quer. Se você vem da 1.6.0 ou de antes, fecha o launcher e extrai o ZIP novo por cima da pasta. Saves e configurações continuam.

Pra remover, os passos tão em [PRIVACIDADE.md](PRIVACIDADE.md). Lá também explica o que ele lê no PC e quando usa a internet. Resumindo: não tem conta, não tem anúncio e ele não manda seus dados pra mim.

## Compilar

Rust 1.98.1, Visual Studio 2022 Build Tools (C++) e Windows SDK.

```powershell
cargo build --release --locked --manifest-path launcher/Cargo.toml -p shinka-launcher
```

Aqui no repositório fica só o launcher. O código dos motores e das ferramentas vai em cada versão, no `Shinka-...-codigo-fonte.zip`, com os scripts.

## Créditos

Não fiz isso do zero. Os motores vêm de outros projetos abertos, e sem eles o Shinka não existiria. Tá todo mundo em [CREDITS.md](CREDITS.md).

A licença é GPL-3.0 ([LICENSE](LICENSE)). As bibliotecas tão em [THIRD-PARTY.txt](THIRD-PARTY.txt) e o aviso legal em [NOTICE](NOTICE). É um projeto independente, sem ligação nenhuma com os donos do jogo, de console ou de marca.
