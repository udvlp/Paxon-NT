No primeiro arranque definem-se o idioma e a procura de atualizações, depois o indicativo e pelo menos um
[dispositivo](page:choose-device).

## Idioma {#language}

O Paxon adota o idioma do sistema se este for alemão ou inglês; caso contrário, pergunta por um de sete: alemão, espanhol, francês,
inglês, italiano, neerlandês e português. Pode ser alterado em **Ferramentas › Idioma**, sem reiniciar. O Paxon usa-o também nos
seus textos às estações, por exemplo nas respostas a [comandos remotos](page:remote-commands); a
[base de dados de estações](page:stations#general) define outro para estações individuais.
No Linux, a locale `C` conta como inglês, mesmo que nenhuma esteja definida.

## Procura de novas versões {#consent}

Com o seu consentimento, o Paxon pergunta ao GitHub pela versão mais recente em cada arranque e depois de hora a hora. Só são
transmitidos o endereço IP e a versão do programa. Sem consentimento, o Paxon só pergunta quando escolhe **Info › Procurar
atualizações**; isto altera-se em **Ferramentas › Definições › Avançado**.

::: since 4.0.4066
A pergunta aparece no primeiro arranque numa faixa por cima da consola, até ser respondida com **Sim** ou **Não**.

![A pergunta sobre o consentimento](scene:update-question)
:::

## Indicativos próprios {#callsign}

1. Escolha **Ferramentas › Definições**, página **Geral**.
2. Em **Indicativos próprios**, clique em **Adicionar**.
3. Introduza em **Indicativo** o indicativo sem SSID, por exemplo `DL1ABC`.
4. Marque em **SSIDs** os SSID que o Paxon pode usar.
5. Confirme com **OK** e depois também as definições.

![O indicativo próprio com três SSID](scene:own-callsign)

O Paxon chama com estes indicativos e aceita ligações dirigidas a eles.

## SSID {#ssid}

O SSID (0 a 15) faz parte do endereço AX.25 e distingue várias estações sob o mesmo indicativo. `DL1ABC` e `DL1ABC-0` são o mesmo
endereço.

Uma ligação é determinada pelo canal de rádio e pelos indicativos de origem e de destino. Para várias ligações simultâneas à mesma
estação remota são, por isso, necessários SSID próprios diferentes. Se no mesmo canal funcionarem outros programas com o seu indicativo,
por exemplo para APRS, também estes precisam de um SSID próprio.
