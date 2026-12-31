Depois de adicionado um computador do rádio, a janela trabalha com o core desse computador. A operação e as caixas de diálogo são as da
operação local; há diferenças nos ficheiros, com várias janelas e com a ligação interrompida.

## Mudar de computador {#switch}

O nome à direita na barra de menus abre a lista dos computadores. Pelo teclado, abre-se com `Ctrl` e a tecla à esquerda do `1`.

![A lista dos computadores na barra de menus](scene:computers)

- A primeira entrada é o próprio computador, reconhecível pela indicação «(local)».
- Um ecrã ao lado do nome representa o próprio computador, um globo outro computador.
- O ponto no símbolo é verde quando a ligação está estabelecida, caso contrário vermelho.
- A dica de contexto indica a versão, o modo de funcionamento, o tempo de funcionamento, o número de janelas, bem como o endereço e a sessão
  no relay.

Ao mudar, as ligações de rádio dos dois computadores mantêm-se, desde que o core aí
[continue sem janela](page:without-window). No arranque seguinte, o Paxon liga-se ao último computador escolhido.
A janela mantém as listas da caixa de diálogo **Ligar** separadas para cada computador.

## Enviar ficheiros {#send}

[Enviar ficheiros](page:send-files) escolhe ficheiros no portátil. O Paxon carrega-os primeiro para o computador do rádio; a barra de estado
mostra o progresso. Só depois começa a transferência via rádio. A partir desse momento, uma interrupção da ligação ao portátil já não a
afeta. Se a estação remota se desligar durante o carregamento, o Paxon não envia o ficheiro e avisa.

## Ir buscar ficheiros {#fetch}

Os ficheiros recebidos estão no computador do rádio. «Ficheiros em …», no menu **Ficheiro**, mostra as pastas deste, a começar pela pasta de
receção:

1. Escolha o ficheiro; com **Pasta superior** chega às restantes pastas e unidades.
2. Clique em **Transferir** e escolha onde o guardar no portátil.

![A pasta de receção do computador do rádio](scene:computer-files)

Os ficheiros de chaves não podem ser transferidos. A mesma vista aparece quando escolhe uma pasta nas definições, pois esta está no
computador do rádio.

## Várias janelas {#windows}

Várias janelas podem trabalhar ao mesmo tempo com um core, por exemplo uma no computador do rádio e outra no portátil. Todas mostram as
mesmas ligações, consolas e definições; o texto enviado aparece em todas. A área de entrada pertence a cada janela.

Se duas janelas alterarem as definições ao mesmo tempo, vale a primeira alteração. A outra janela comunica de que computador ela provém e
adota o novo estado; repita então a sua alteração.

No mesmo computador, um novo arranque do programa só abre uma segunda janela se, em **Funcionamento sem janela**, estiver ativada a opção
**Iniciar o Paxon de novo abre outra janela com as mesmas ligações**.

## Ligação interrompida {#interrupted}

Se a ligação ao computador do rádio cair, aparece ao fim de três segundos um aviso por cima das consolas:

![Aviso da ligação interrompida ao computador do rádio](scene:link-lost)

- O próprio Paxon volta a ligar-se, por fim a cada dez segundos. **Tentar agora** desencadeia de imediato uma tentativa.
- **Trabalhar neste computador** muda para o core local.
- Entretanto, o computador do rádio continua as ligações de rádio e as transferências em curso. Restabelecida a ligação, as consolas mostram
  o texto recebido nesse intervalo.
- As linhas introduzidas durante a interrupção não são enviadas, nem mais tarde. O aviso indica quantas são.

Se o computador do rádio não estiver acessível no arranque do programa, o Paxon repete a tentativa enquanto a pergunta estiver aberta.
**Trabalhar neste computador** inicia em vez disso o core local.

## Restrições {#limits}

- Os serviços configuram-se no próprio computador do rádio, não a partir do portátil. Sobre os acessos, ver
  [Computadores autorizados](page:manage-access#allowed).
- **Ficheiro › Cópia de segurança** abrange só o próprio computador. A cópia do computador do rádio faz-se nele ou com
  [`paxon-core --backup`](page:server#backup).
- Cada janela emite sons e notificações segundo as suas próprias definições.

## Resolução de problemas {#trouble}

A ligação cai repetidamente
:   Verifique o Wi-Fi e as funções de poupança de energia dos dois computadores. O computador do rádio não pode entrar em suspensão.

«… já não conhece este computador»
:   A chave foi bloqueada ou substituída. Autorize aí de novo o computador e introduza a nova linha de acesso com
    **Introduzir um novo acesso**.

«O Paxon no outro computador é demasiado antigo …»
:   A função exige uma versão mais recente no computador do rádio; ver [Atualizar o outro lado](page:manage-access#update).
