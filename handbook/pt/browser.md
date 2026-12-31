A janela do Paxon funciona também como página web no browser de um computador: [desktop.paxon.app](https://desktop.paxon.app/). Nada é
instalado. A operação e as caixas de diálogo são as da janela instalada; dos dispositivos e das ligações encarrega-se o core no *computador do
rádio*. Para telemóveis e tablets existe, em vez disso, a app [Paxon Remote](https://remote.paxon.app/).

## Requisitos {#needs}

- Um browser de computador atual, com JavaScript e WebAssembly.
- No computador do rádio, o Paxon NT a partir da versão 4.0.4037. O core continua aí também [sem janela](page:without-window).
- Um caminho por `wss://`, em regra o [relay](page:relay). Uma página carregada por HTTPS não pode abrir WebSockets não cifrados (`ws://`)
  para outros computadores; por isso, com um endereço da [rede local](page:lan) a ligação não se estabelece.

## Configurar o acesso {#setup}

No computador do rádio:

1. [Ative o relay](page:relay#radio-computer).
2. Em **Acessível a partir de outros computadores**, clique em **Autorizar um computador**, atribua um nome, por exemplo `browser-laptop`, e
   clique em **Autorizar**.
3. Passe a linha de acesso `paxon://connect?…` para o computador com o browser.

No browser:

4. Abra [desktop.paxon.app](https://desktop.paxon.app/). Aparece a caixa de diálogo **Adicionar outro computador**.
5. Cole a linha em **Linha de acesso** com `Ctrl+V`. A página não a vai buscar por si à área de transferência.
6. Clique em **OK**. O Paxon testa a ligação e muda para o computador do rádio.

Daí em diante, a página liga-se por si ao último computador escolhido. Outros computadores adicionam-se [à direita na barra de
menus](page:working-remotely#switch), como na janela instalada.

A linha de acesso também pode ser acrescentada ao endereço, depois de um `#`: `https://desktop.paxon.app/#paxon://connect?…`. O browser não
transmite essa parte ao servidor web, e a página retira-a de imediato da barra de endereço.

::: warning
A linha de acesso contém a chave e dá [acesso total](page:remote-overview#security). Nunca passe a outros o endereço com a linha acrescentada,
nem o guarde nos marcadores. Cada browser recebe um acesso próprio, para poder ser bloqueado individualmente.
:::

## Dados guardados {#storage}

As definições da janela, as áreas de entrada, a lista dos computadores e as respetivas chaves estão no armazenamento local do browser. Se os
dados do site forem apagados, perdem-se; os dados do computador do rádio não são afetados.

Num computador alheio:

1. Abra a página numa janela privada e feche-a depois de a usar.
2. Bloqueie em seguida o acesso no computador do rádio, em **Computadores autorizados**; ver [Acessos](page:manage-access#allowed).

## Fecho e interrupção {#interrupted}

As ligações de rádio são mantidas pelo core. Conservam-se quando fecha ou recarrega a página ou quando a rede falha, desde que o core
[continue sem janela](page:without-window). Depois de uma interrupção, a página volta a ligar-se por si; as consolas mostram então o texto
recebido nesse intervalo. As linhas introduzidas durante a interrupção [não são enviadas](page:working-remotely#interrupted).

Em cada browser, o Paxon só está ativo num separador. Um segundo separador propõe, com «Usar aqui», ficar com a janela; o primeiro cede-a
então.

## Diferenças em relação à janela instalada {#differences}

| Função | No browser |
|---|---|
| Caixas de diálogo | molduras dentro da página |
| [Enviar ficheiros](page:send-files) | seletor de ficheiros do browser, ou arrastar para a janela |
| Ficheiros recebidos | ficam na pasta de receção do computador do rádio; vão buscar-se com [«Ficheiros em …»](page:working-remotely#fetch) |
| Ficheiros que a janela guarda (texto de uma consola, [gravação](page:monitor#record), ficheiros que foi buscar) | transferências do browser |
| **Colar** no menu de contexto | o browser pede autorização; `Ctrl+V` não precisa dela |
| Sons | só depois do primeiro clique na página; um ficheiro de som próprio com mais de 1 MB só fica até fechar a página |
| Notificações | após autorização; o browser pede-a ao ativá-las ou na primeira notificação |
| Teclas do browser | `Ctrl+W`, `Ctrl+N` e `Ctrl+T` não chegam ao Paxon |
| Atualização | dispensável; a página é sempre a versão mais recente e, para um core com um protocolo mais antigo, carrega a que lhe corresponde |

Não estão incluídos:

- um core próprio com dispositivos, nem a configuração de serviços,
- a [cópia de segurança](page:backup) e a procura de novas versões,
- a assinatura com [PGP](page:pgp); as assinaturas recebidas continuam a ser verificadas pelo computador do rádio,
- a [atualização do outro lado](page:manage-access#update).

## Resolução de problemas {#trouble}

«Não é possível chegar ao outro computador»
:   O computador do rádio está desligado ou não tem sessão iniciada no relay, ou o acesso contém apenas um endereço. Ative o relay, autorize
    depois de novo o browser com o mesmo nome e use a nova linha de acesso.

«A linha de acesso não contém um relay…»; **OK** continua a cinzento
:   O relay não estava ativo no computador do rádio quando o browser foi autorizado. Ative-o, autorize depois de novo o browser com o mesmo
    nome e use a nova linha de acesso.

«O outro computador não conhece esta chave»
:   O acesso foi bloqueado ou dado de novo com o mesmo nome. Autorize outra vez o browser.

«O Paxon no outro computador é demasiado antigo …»
:   O computador do rádio tem uma versão anterior à 4.0.4037. Atualize-a aí.

«O Paxon já está aberto noutro separador.»
:   «Usar aqui» traz a janela para este separador.

«O Paxon parou devido a um erro.»
:   «Recarregar» volta a iniciar a janela. As ligações de rádio mantêm-se.

A página pede um acesso de cada vez que é aberta
:   O browser apaga os dados do site ao fechar, ou a janela é privada.

Sem sons ou notificações
:   Clique uma vez na página. Verifique nas definições do browser se a página pode mostrar notificações e reproduzir som.
