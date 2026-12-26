Esta página descreve a operação à distância na rede local. Os dispositivos e as ligações funcionam no *computador do rádio*; a operação
faz-se a partir de um segundo computador, aqui o *portátil*. O Paxon está instalado em ambos, de preferência na mesma versão.

## Configurar o computador do rádio {#radio-computer}

1. Clique no nome do computador, à direita na barra de menus, e escolha **Acessível a partir de outros computadores**.
2. Na página **Acesso**, escolha a definição **Na rede local** e clique em **Aplicar**.
3. Anote o endereço mostrado por baixo, na imagem `192.0.2.34`. Um outro endereço ou uma porta diferente de 7040 podem ser definidos em
   **Mais**.

![A caixa de diálogo «Acessível a partir de outros computadores» com um portátil autorizado](scene:remote-access)

Cada computador que acede precisa de uma chave própria:

4. Clique em **Autorizar um computador**.
5. Atribua um nome, por exemplo `laptop`, e clique em **Autorizar**.
6. Passe a *linha de acesso* mostrada para o portátil com **Copiar**.

![A linha de acesso para o portátil como código QR e como texto](scene:allow-computer)

::: warning
A linha de acesso contém a chave. Quem a possuir e alcançar a rede pode emitir com o seu indicativo. Transmita-a por uma via segura e apague
depois as cópias.
:::

## Configurar o portátil {#laptop}

1. Clique no nome do computador, à direita na barra de menus, e escolha **Adicionar outro computador**.
2. Cole a linha em **Linha de acesso**; se estiver na área de transferência, o próprio Paxon a coloca. O campo é esvaziado depois de
   avaliado.
3. Clique em **À mão** e introduza em **Endereço** o endereço do computador do rádio: `192.0.2.34`. Sem relay, não está incluído na linha
   de acesso.
4. **Nome curto** define a designação na barra de menus, por exemplo `funkpc`; se ficar vazio, vale o nome do outro computador.
5. Clique em **OK**.

![A caixa de diálogo «Adicionar outro computador» com o endereço do computador do rádio](scene:add-computer)

O Paxon testa a ligação. Se esta não se estabelecer, a caixa de diálogo indica o motivo e, se quiser, adiciona o computador na mesma.

O Paxon muda para o computador do rádio. Na barra de menus aparece `funkpc` com um globo, as consolas mostram o histórico desse computador.
No arranque seguinte, o portátil restabelece a ligação por si.

## Mudar entre computadores {#switch}

Um clique no nome do computador abre a lista; a primeira entrada é o próprio computador. As ligações de rádio existentes mantêm-se ao mudar.

O Paxon tem de estar a funcionar no computador do rádio; para funcionar sem uma janela aberta, ver
[Funcionamento sem janela](page:without-window). Os ficheiros, várias janelas e as interrupções da ligação são tratados em
[Trabalhar no outro computador](page:working-remotely).

## Bloquear um acesso {#block}

No computador do rádio, escolha a entrada em **Computadores autorizados** e clique em **Bloquear**. A ligação é cortada de imediato e a chave
deixa de ser válida. Em caso de perda de um computador, isto deve ser feito sem demora.

## Resolução de problemas {#trouble}

«Não é possível chegar ao outro computador»
:   Verifique se o Paxon está a funcionar no computador do rádio e se o endereço está certo. A firewall deste tem de autorizar a porta TCP
    7040 a partir da rede local, no Linux com ufw através de `sudo ufw allow 7040/tcp`, no Windows através da autorização em redes privadas.

«O outro computador não conhece esta chave»
:   O acesso foi bloqueado ou dado de novo com o mesmo nome. Autorize outra vez o computador e use a nova linha de acesso.

Passado algum tempo, a ligação deixa de funcionar
:   O computador do rádio recebeu outro endereço por DHCP. Configure no router uma atribuição fixa.

**OK** está a cinzento
:   O texto por cima indica o que falta.
