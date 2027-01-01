# Mapa de rede

Todas as conexões são HTTPS, pelo WinHTTP do Windows, com o certificado conferido por ele. Ao abrir o programa já preparado, nada acontece.

| Destino | Quando | O que sai | O que chega | Como é conferido | Sem internet |
|---|---|---|---|---|---|
| `api.github.com/repos/JvShinka/shinka-launcher/releases` | Clique em procurar atualizações | Pedido GET, sem dados do PC | Lista de versões | Tamanho limitado e formato lido com regras | Aviso, e o resto continua |
| `github.com/JvShinka/shinka-launcher/releases` | Clique para abrir a página | Aberto no navegador | Página | Endereço fixo | O navegador avisa |
| `github.com` (SDL 3.4.20) | Clique em Baixar e confirmação | Pedido GET | ZIP do fabricante | SHA-256 de cada arquivo usado | Aviso, nada muda |
| `github.com/NVIDIA-RTX/Streamline` (DLSS) | Clique em Instalar ou Baixar e confirmação | Pedido GET, em até 8 conexões | ZIP da NVIDIA | SHA-256 de cada arquivo usado e assinatura | Aviso, nada muda |
| `api.nuget.org` (DirectX 12 e DirectStorage) | Clique em Instalar e confirmação | Pedido GET | Pacote da Microsoft | SHA-256 de cada arquivo usado e assinatura | Aviso, nada muda |
| `github.com/sdli1995/dlssg_for_sm86` (desbloqueio de terceiros, RTX 20 e 30) | Clique em Instalar e confirmação | Pedido GET | ZIP do autor | SHA-256 do pacote | Aviso, nada muda |
| `www.nvidia.com` e `gfwsl.geforce.com` | Ao conferir o PC na primeira vez e ao abrir Diagnóstico, Instalação, em placas NVIDIA | O código do modelo da placa e a versão do Windows, como na página de drivers deles | O driver mais novo | Só aceita endereços da NVIDIA | Mostra só a versão instalada |
| `www.amd.com` | Nos mesmos momentos, em placas AMD | Pedido GET, sem dados do PC | Página de drivers | Só aceita endereços da AMD | Mostra só a versão instalada |
| `dsadata.intel.com` | Nos mesmos momentos, em placas Intel | Pedido GET, sem dados do PC | Tamanho do assistente da Intel | Endereço fixo | Mostra só a versão instalada |
| `*.download.nvidia.com`, `drivers.amd.com` e `dsadata.intel.com` | Clique em Instalar e confirmação | Pedido GET | Instalador do driver | Assinatura digital do fabricante | Aviso, nada muda |
| `aka.ms` (Visual C++) | Clique em Baixar e confirmação | Pedido GET | Instalador da Microsoft | Assinatura digital da Microsoft | Aviso, nada muda |
| `github.com/JvShinka/shinka-launcher/issues/new` | Clique em Enviar ao desenvolvedor e em Abrir a página | Aberto no navegador, sem nenhum dado no endereço | Página em branco | Endereço fixo | O navegador avisa |
| Páginas da NVIDIA, AMD, Intel e Microsoft | Clique em Abrir página oficial | Aberto no navegador | Página | Lista fixa de endereços | O navegador avisa |

Os downloads ficam em `launcher\baixados`, dentro da pasta do Shinka, e são apagados depois de instalados.

O programa não recebe conexões e não abre portas.
