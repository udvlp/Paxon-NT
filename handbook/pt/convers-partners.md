Um parceiro é o servidor de convers de outro node. Através do link, os dois servidores trocam os participantes, os temas e os textos de
todos os canais.

![Três servidores ligados e um segundo caminho que criaria um ciclo](drawing:convers)

## Introduzir parceiros {#add}

Combine o link com o operador do outro lado e introduza-o em **Ferramentas › PaxNet**, na página **Convers**, uma linha por parceiro:

![Dois parceiros, um por AX.25 e outro por TCP](scene:convers-partners)

| Linha | Link |
|---|---|
| `DB0ABC` | por AX.25, o PaxNet escolhe o caminho como num connect |
| `2:DB0NET DB0DIG` | na porta 2 através do digipeater DB0DIG |
| `convers.example.org:3600` | por TCP; sem indicação da porta, 3600 |

O sysop pode introduzir parceiros também no convers: `/links + 2:DB0ABC` e `/links - DB0ABC`.

## Indicativo do link {#call}

Entre vizinhos diretos já existe a ligação para o FlexNet ou o NET/ROM. Para o convers é necessário um segundo par de indicativos: o PaxNet
usa o SSID livre mais alto do seu intervalo. Por isso, **SSID de** e **a** têm de abranger pelo menos dois SSID. O outro lado vê o connect a
partir deste indicativo.

## Outro lado {#other-side}

| Software | Entrada |
|---|---|
| PaxNet | DB0XYZ como parceiro; os dois lados chamam, o segundo link é dispensado |
| (X)NET | DB0XYZ como link no servidor de convers; experimentado por AX.25 nos dois sentidos |
| conversd | servidor `db0xyz` como link permitido; experimentado por TCP |

Por TCP é sempre o PaxNet que estabelece a ligação; ele próprio não aceita nenhuma. Por isso, dois nodes com PaxNet ligam-se por AX.25, por
exemplo num percurso AXUDP. O nome do servidor é o indicativo em minúsculas.

## Estrutura da rede {#topology}

Entre dois servidores só pode haver um caminho. Se o PaxNet detetar um ciclo, termina o link e só volta a tentá-lo ao fim de 30 minutos. Não
é, portanto, possível introduzir em paralelo um caminho alternativo; em caso de falha, altere a linha.

## Comportamento {#behaviour}

- O PaxNet chama um parceiro 15 segundos depois do arranque; por AX.25, um dos dois lados só ao fim de 75 segundos, para que os connects não
  se cruzem.
- Depois de um insucesso, a tentativa seguinte ocorre ao fim de 75 segundos; o intervalo duplica até chegar a uma hora.
- Os parceiros são admitidos independentemente de **Os utilizadores podem ligar-se**.
- Os links por TCP são restabelecidos depois de um reinício.

## Resolução de problemas {#trouble}

`/links` mostra o estado dos links e, ao sysop, também os parceiros sem link.

O link não se estabelece
:   Verifique o caminho com um connect do prompt para o parceiro. Por TCP, o outro lado pode estar a bloquear um servidor desconhecido.

O parceiro aparece como utilizador no prompt
:   Falta a entrada num dos lados.

Não há link com um vizinho direto
:   O PaxNet tem apenas um SSID, ou todos os outros estão ocupados com `LOCAL`.

O link termina pouco depois, seguindo-se uma pausa de 30 minutos
:   Existe um segundo caminho para o mesmo servidor. `/hosts db0abc` mostra-o.
