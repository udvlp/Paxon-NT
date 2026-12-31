Um TNC ou uma placa de som só podem ser abertos por um programa de cada vez. Por isso, o Paxon disponibiliza os seus canais de rádio a outros
programas através de um servidor KISS e de um servidor AGWPE, por exemplo para um mapa APRS.

::: since 4.0.4071
Scripts e agentes de IA têm uma interface própria, ver [Scripts e agentes de IA](page:scripts).
:::

## Ativar {#switch-on}

1. Clique no nome do computador, à direita na barra de menus, e escolha **Acessível a partir de outros computadores**.
2. Na página **Servidor KISS**, ative a opção **Ligar o servidor KISS**.
3. Clique em **Aplicar**. Por baixo aparece o endereço do servidor.
4. No outro programa, escolha *KISS sobre TCP* (também *TCPKISS* ou *Network KISS*) com o endereço `127.0.0.1` e a porta `8001`.

![A página «Servidor KISS» com um programa ligado](scene:kiss-server)

A página lista os programas ligados. As tramas que enviam aparecem no [monitor](page:monitor).

## KISS ou AGWPE {#which}

| Página | Utilização |
|---|---|
| **Servidor KISS** | programas que falam com um TNC KISS por TCP; a camada 2 está no programa |
| **Servidor AGWPE** | programas para o AGW Packet Engine; além disso, ligações pela camada 2 do Paxon e dados do monitor |

Os dois servidores podem funcionar ao mesmo tempo. São habituais a porta 8001 para KISS e 8000 para AGWPE. Para APRS servem ambos.

::: since 4.0.4065
Se um programa emitir por KISS com ACKMODE, o Paxon confirma cada trama logo que esta tenha sido emitida.
:::

## Ligações {#connections}

Através do servidor AGWPE, um programa pode estabelecer ligações e aceitá-las com o indicativo que registou. Atribua-lhe um SSID que o Paxon
não use: as ligações dirigidas a indicativos próprios do Paxon vão sempre para o Paxon. Se dois programas registarem o mesmo indicativo,
fica com ele o primeiro.

Estas ligações não ocupam nenhum canal no Paxon. A página **Servidor AGWPE** mostra-as junto do respetivo programa. Se o programa terminar, o
Paxon desliga as ligações dele.

Os programas com camada 2 própria podem manter ligações também por KISS, mas não através de TNC em hostmode nem do FlexNet.

## Definições {#settings}

| Definição | Significado |
|---|---|
| **Só programas neste computador** | acesso apenas local |
| **Também programas na rede local** | acesso a partir de outros computadores pelo endereço deste |
| **Só estes endereços** | restrição a endereços ou redes, separados por vírgulas, por exemplo `192.168.1.0/24`; vazio: todos |
| **Canal** | um canal de rádio ou **Todos os canais**; neste caso, o programa escolhe pelo número da porta, a lista por baixo mostra a correspondência |
| **Os programas também recebem o que o Paxon e os outros transmitem** | desmarcado, só recebem as tramas recebidas |

::: warning
KISS e AGWPE não têm autenticação eficaz. Quem alcançar a porta pode emitir com os seus rádios. Abra-a apenas em redes de confiança, de
preferência só para determinados endereços, e não a redirecione a partir da Internet.
:::

## Resolução de problemas {#trouble}

«Ainda não funciona»
:   A porta está ocupada, muitas vezes pelo Dire Wolf em 8001. Escolha outra, também no programa.

«Um dispositivo do Paxon já se liga à porta 8001 deste computador»
:   O Dire Wolf está configurado como [dispositivo](page:devices) e está ele próprio à escuta nesta porta. Escolha outra para o servidor, por
    exemplo 8002.

O programa não recebe nada
:   Verifique se a página o mostra como ligado e compare o número da porta. Alguns programas contam a partir de 0, outros a partir de 1.

O programa não emite
:   O canal de rádio tem de estar pronto no Paxon. Se a trama aparecer no monitor, o Paxon enviou-a.

O programa não estabelece nenhuma ligação
:   As ligações pela camada 2 do Paxon exigem o **Servidor AGWPE**. Verifique o número da porta e, no monitor, se o `SABM` é enviado e
    respondido.

O programa não está acessível
:   Tem de registar o seu indicativo, e este não pode estar introduzido no Paxon.

Através de um TNC em hostmode ou do FlexNet, o programa só recebe
:   Estes dispositivos só aceitam tramas UI com texto, como no APRS, e ligações através do **Servidor AGWPE**.

Falta um canal de rádio na lista
:   Os canais de rádio de TNC em hostmode e do FlexNet só aparecem com o dispositivo a funcionar.
