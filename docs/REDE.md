# Mapa de rede

Todas as conexões são HTTPS, pelo WinHTTP do Windows, com o certificado conferido por ele. Nada acontece ao abrir o programa.

| Destino | Quando | O que sai | O que chega | Como é conferido | Sem internet |
|---|---|---|---|---|---|
| `api.github.com/repos/JvShinka/shinka-launcher/releases` | Clique em procurar atualizações | Pedido GET, sem dados do PC | Lista de versões | Tamanho limitado e formato lido com regras | Aviso, e o resto continua |
| `github.com/JvShinka/shinka-launcher/releases` | Clique para abrir a página | Aberto no navegador | Página | Endereço fixo | O navegador avisa |
| `github.com` (Streamline 2.14.16, SDL 3.4.20) | Clique em Baixar e confirmação | Pedido GET | ZIP do fabricante | SHA-256 de cada arquivo usado | Aviso, nada muda |
| `raw.githubusercontent.com` / `github.com` (DLSS 310.9.16) | Clique em Baixar e confirmação | Pedido GET | DLL do fabricante | SHA-256 | Aviso, nada muda |
| `aka.ms` (Visual C++) | Clique em Baixar e confirmação | Pedido GET | Instalador da Microsoft | Assinatura digital da Microsoft | Aviso, nada muda |
| `github.com/JvShinka/shinka-launcher/issues/new` | Clique em Enviar ao desenvolvedor e em Abrir a página | Aberto no navegador, sem nenhum dado no endereço | Página em branco | Endereço fixo | O navegador avisa |
| Páginas da NVIDIA, AMD, Intel e Microsoft | Clique em Abrir página oficial | Aberto no navegador | Página | Lista fixa de endereços | O navegador avisa |

O programa não recebe conexões e não abre portas.
