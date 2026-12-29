Uma estação sem protocolo de rede próprio, como uma BBS, é introduzida como vizinho local. O PaxNet anuncia-a na rede e passa-lhe os
connects.

![Connects a DB0XYZ e à BBS DB0XYZ-8](drawing:paxnet-mailbox)

## BBS com indicativo próprio {#own-call}

A linha na página **Vizinhos** indica a porta, o indicativo e `LOCAL`:

```
1 DB0MBX-8 LOCAL
```

Os utilizadores alcançam a BBS no prompt com `C DB0MBX-8`. Os vizinhos FlexNet recebem-na como destino com custo 20. Se ocupar vários SSID,
o mais alto vem a seguir: `1 DB0MBX-8 LOCAL 9` abrange 8 e 9.

## BBS com um SSID do node {#own-ssid}

Uma BBS pode também receber um SSID do intervalo do PaxNet:

```
1 DB0XYZ-8 LOCAL
```

- Os connects a DB0XYZ-8 vão, de toda a rede, para a BBS; no prompt basta `C -8`.
- Se ela deixar quatro SABM sem resposta, ficar em silêncio durante 20 segundos ou recusar, o PaxNet recebe no prompt quem chama. Por AXUDP isso
  demora cerca de 4 segundos. Durante três minutos, as chamadas seguintes vão diretamente para lá, a não ser que a BBS se volte a ouvir.
- Os vizinhos não recebem um destino adicional, pois o SSID já pertence ao node.
- O PaxNet tem de ficar com pelo menos um SSID para si.

## Caracteres do FlexNet {#signs}

::: since 4.0.4062
Em vez de `LOCAL` bastam os caracteres do FlexNet no fim da linha; o SSID mais alto vem antes: `1 DB0MBX-8 9 $`. Em nenhum destes casos o
PaxNet mede o tempo.

| Linha | Efeito |
|---|---|
| `1 DB0MBX-8 $` | como `1 DB0MBX-8 LOCAL` |
| `1 DB0ABC-9 #` | o mesmo, mas só o sysop vê a estação em `LINKS`, `DESTINATIONS` e `FIND` |

Uma estação com `#`, por exemplo um terminal de serviço, continua acessível a quem conheça o seu indicativo. É anunciada aos vizinhos; com
`1 DB0ABC-9 LOCAL )` nem isso.
:::

::: since 4.0.4063
Com `@`, o PaxNet verifica continuamente se a estação está presente: `1 DB0MBX-8 @`. Envia-lhe um SABM de três em três minutos e, após uma
falha, a cada minuto. Como resposta basta UA ou DM; após UA, o PaxNet desliga logo com DISC. `LINKS` mostra o tempo medido em 1/10 s, por exemplo
`3/-`, que é também o custo do destino.

- Se a estação não responder, já ninguém espera: com um SSID do node, quem chama recebe logo o prompt; com um indicativo próprio da estação,
  uma recusa. Os vizinhos ficam a saber que o destino falta.
- Assim que o PaxNet volta a ouvir a estação, repete a verificação.
- A BBS pode bloquear o indicativo do node, desde que recuse o connect com DM.
:::

## Percurso até à BBS {#link}

| BBS | Percurso |
|---|---|
| noutro computador | AXUDP |
| no mesmo computador | AXUDP por `127.0.0.1` com duas portas UDP diferentes |
| atrás de um TNC | 6PACK ou KISS numa porta série |

Neste percurso, mantenha marcada a opção **Os utilizadores podem ligar-se** se a própria BBS estabelecer connects através do PaxNet, por
exemplo para store and forward. Para o node, ela é um utilizador.

## Terminal do operador {#terminal}

Os indicativos próprios do Paxon estão acessíveis através do canal «PaxNet»: um utilizador faz no prompt `C DL1ABC` e o connect aparece no
terminal. Para isso não é preciso qualquer entrada.

## Resolução de problemas {#trouble}

Em vez da BBS responde o prompt
:   A BBS não aceitou o connect. Verifique o percurso com um connect a partir do terminal, e o número da porta na linha.

A BBS não consegue ligar-se através do PaxNet
:   Falta ao canal a opção **Os utilizadores podem ligar-se**, ou o valor de **Ligações por estação** é demasiado baixo.
