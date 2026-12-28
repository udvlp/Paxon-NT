O Paxon pode procurar novas versões no GitHub e instalá-las. As definições e os dados mantêm-se.

## Procura automática {#automatic}

Após consentimento no primeiro arranque, o Paxon pergunta em cada arranque e depois de hora a hora. A definição chama-se
**Verificar regularmente se há uma nova versão do Paxon** e está em **Ferramentas › Definições › Avançado**.

O pedido vai para `api.github.com`. O GitHub fica a saber o endereço IP, a hora e a versão do programa (`User-Agent: Paxon-NT/…`), mais
nada.

Uma nova versão aparece como botão realçado com o seu número na barra de menus, à esquerda do computador. Um clique nele transfere-a,
instala-a e reinicia o Paxon. Depois retoma as ligações existentes. Com ZIP e `tar.gz`, o clique abre a página de transferência.

## Procura manual {#now}

A procura manual pergunta ao GitHub mesmo que a automática esteja desativada.

1. Escolha **Info › Procurar atualizações**.
2. Confirme com **Sim** a instalação de uma versão encontrada.
3. O Paxon transfere-a, instala-a e reinicia. As ligações existentes são depois retomadas como após
   [sair](page:connecting#quit).

| Pacote | Instalação |
|---|---|
| Instalador do Windows | pelo Paxon; o Windows pede direitos de administrador |
| macOS, AppImage | pelo Paxon |
| Pacotes Linux | pelo Paxon, depois de introduzida a palavra-passe de administrador |
| ZIP, `tar.gz` | à mão; o Paxon abre a página de transferência |

## Verificação do que foi transferido {#check}

O pacote e o `SHA256SUMS.txt` provêm da mesma versão publicada no GitHub. Só se instala se a soma de verificação coincidir e, no Windows,
além disso, só com uma assinatura válida do mesmo editor do programa instalado.

*Pacotes Linux*
:   O sistema pede a palavra-passe através do `pkexec`. Depois, o `paxon-core` transfere com direitos de root os pacotes `paxon-core` e
    `paxon`, verifica-os e instala-os com o gestor de pacotes. Antes de reiniciar, o Paxon pergunta.

*AppImage*
:   Se o ficheiro tiver o nome da versão publicada (`Paxon-<version>-x86_64.AppImage`), também o novo fica com o respetivo nome publicado.
    Um ficheiro com outro nome mantém-no.

Se o Paxon funcionar em segundo plano ou sem janela, também essa parte é substituída e reiniciada.

## Alterações {#whats-new}

Todas as alterações estão no [registo de alterações](https://github.com/udvlp/Paxon-NT/blob/main/CHANGELOG.md). A versão instalada consta
de **Info › Acerca de**.

## Resolução de problemas {#trouble}

«A procura de uma nova versão falhou»
:   Não há ligação ao GitHub, por exemplo por falta de acesso à Internet ou devido a uma firewall. O Paxon repete a procura.

«Não é possível instalar o Paxon NT … a partir daqui, porque …»
:   No Linux falta o `pkexec` ou, na sessão, um agente polkit que peça a palavra-passe. Instale os pacotes à mão.

«Não foi possível transferir o Paxon NT …»
:   Transfira o pacote à mão e [instale-o](page:install) por cima da versão existente.
