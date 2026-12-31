# Segurança

## Como avisar de uma falha

Use a opção **Report a vulnerability** na aba Security deste repositório. Se ela não aparecer, abra uma issue dizendo só que encontrou uma falha, sem os detalhes. Não anexe jogos salvos, senhas nem relatórios que você não leu.

Só a versão publicada mais nova recebe correções.

## O que o programa faz para se proteger

- Só fala com endereços HTTPS fixos no código, e só depois de um clique.
- Cada componente baixado tem o SHA-256 conferido com o valor publicado. O instalador da Microsoft precisa da assinatura válida dela.
- Só abre no navegador páginas dos fabricantes listados.
- Confere caminhos de arquivos ZIP antes de extrair.
- Grava em um arquivo ao lado e troca no fim, para uma queda de energia não deixar meio arquivo.
- Não pede administrador para abrir.

## O que você deve saber

- **O executável não tem assinatura digital.** O Windows pode avisar que não conhece o autor. Confira o SHA-256 publicado junto com a versão.
- Se o seu antivírus acusar algum arquivo, não desligue a proteção: abra uma issue com o nome do arquivo e do aviso.
- Baixe só pela página de versões deste repositório.

O estudo de ameaças está em [docs/AMEACAS.md](docs/AMEACAS.md) e o mapa de rede em [docs/REDE.md](docs/REDE.md).
