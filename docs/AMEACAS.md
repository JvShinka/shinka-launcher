# Estudo de ameaças

Vale para o launcher deste repositório. O jogo e as bibliotecas dos fabricantes não foram auditados aqui.

| Risco | Como poderia acontecer | O que o programa faz | O que ainda resta |
|---|---|---|---|
| Atualização falsa | Alguém troca o arquivo no caminho ou na página | O launcher só baixa depois do sim, só do repositório do projeto e por HTTPS. Confere o SHA-256 do ZIP e o de cada arquivo antes de trocar qualquer um, e a versão anterior fica guardada | Sem assinatura digital, quem controlar a conta do repositório pode publicar outra coisa |
| Biblioteca trocada | Uma DLL maliciosa na pasta do jogo | Componentes conferidos por SHA-256 na página Diagnóstico | A conferência avisa, mas não impede uma troca feita depois dela |
| ZIP malicioso | Caminhos como `..\..\arquivo` | Caminhos conferidos, só arquivos esperados são tirados do ZIP, tamanho limitado | — |
| Mod malicioso | Uma DLL ou script de mod | Mods são escolha de quem joga e aparecem na página Mods. Antes de instalar, o Shinka avisa do risco. Programas e scripts do Windows não entram, nem arquivos com o nome dos do motor | Um mod com DLL roda com as permissões do usuário |
| Pasta trocada por atalho | Um link leva a gravação para outra pasta | Caminhos resolvidos e conferidos antes de gravar | — |
| Perda de jogos salvos | Falha no meio de uma gravação | Cópia antes, gravação ao lado e troca no fim. A pasta original do jogo é só lida. Importar e restaurar também copiam antes, e uma troca interrompida é desfeita no próximo início | Defeito no disco |
| Configuração corrompida | Queda de energia ou edição errada | Cópias numeradas e volta com um clique | — |
| Dados pessoais em relatório | Nome de usuário em caminhos | Troca por palavras neutras, com teste automático | Um nome dentro do texto de um mod pode escapar: leia antes de enviar |
| Permissão demais | Rodar como administrador sem precisar | O manifesto pede só o usuário comum. A permissão de administrador só aparece para o instalador do Visual C++, depois de um clique | — |
| Dois inícios ao mesmo tempo | Clique duplo ou duas janelas | Trava do Windows e botão que some durante o início | — |
