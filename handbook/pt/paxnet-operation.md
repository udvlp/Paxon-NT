Esta página trata da vigilância, dos beacons, dos bloqueios e dos reinícios do node.

## Estado do PaxNet {#status}

**Ver › Estado do PaxNet** mostra o node em funcionamento, também o de outro computador.

![Os vizinhos na janela Estado do PaxNet](scene:paxnet-status)

| Página | Conteúdo | Ação |
|---|---|---|
| **Vizinhos** | estado, tempo nos dois sentidos, custo, número de destinos | **Restabelecer** repõe o link |
| **Destinos** | todos os nodes e estações acessíveis, com custo e vizinho | **Procurar** filtra por indicativo ou alias |
| **Ligações** | utilizadores no prompt e ligações de passagem | **Desligar** termina uma ligação |

Os custos do FlexNet e do INP3 são tempos em 1/10 s, menor é melhor. No NET/ROM aparece a qualidade com `Q`, maior é melhor.

::: since 4.0.4069
Com a [BBS](page:paxnet-mailbox) ligada, a linha por cima das páginas indica o número de mensagens, o das não lidas e o tamanho.
:::

## Beacons {#beacons}

Os beacons do node estão em **Ligação › Beacon**: escolha como indicativo o do PaxNet. Ficam suspensos enquanto o PaxNet estiver desligado.
O texto, o intervalo e as variáveis são descritos em [Beacon e APRS](page:beacon-aprs).

Via rádio, o sysop edita-os com `WRITE B`, por linha `minutos porta destino [digipeaters] :texto`:

```
30 1 QST :PaxNet DB0XYZ, JO40AA
```

`*` em vez do número da porta emite em todos os canais do node. `BEACONS` mostra a lista a qualquer utilizador.

## Lista de bloqueio {#blocked}

A página **Bloqueio** em **Ferramentas › PaxNet** contém por linha `[porta:]padrão [ligações]`:

| Linha | Efeito |
|---|---|
| `DL1ABC` | bloqueada, todos os SSID, todas as portas |
| `1:DL1ABC` | bloqueada na porta 1 |
| `2:DL* 3` | no máximo três ligações por estação na porta 2 |
| `N0CALL*` | todos os indicativos com este começo |

O indicativo escreve-se sem SSID. Vale a primeira linha que corresponder. Os vizinhos introduzidos não são afetados.

## Reinício {#restart}

Ao terminar, o PaxNet guarda os vizinhos, os utilizadores e as ligações de passagem e retoma-os depois do arranque, desde que não tenham
passado mais de 15 minutos. As estações só notam uma pausa. O mesmo vale para as atualizações.

Os links do convers por TCP são estabelecidos de novo; os restantes, só se, depois de uma atualização, mudar a versão que o PaxNet anuncia
no convers (`pax-4.0`, sem o último número). Só assim os parceiros ficam a conhecer a nova. Depois de uma falha do programa ou de energia,
todas as ligações se perdem.

## Registo {#log}

O `paxon-core.log`, na pasta de dados, contém as mudanças de estado das portas e dos vizinhos, bem como os inícios de sessão e as alterações
do sysop. No Linux com systemd, consta também do journal.

## Cópia de segurança {#backup}

As definições do PaxNet fazem parte da [cópia de segurança](page:backup). A palavra-passe de sysop só está contida se as palavras-passe
forem incluídas.

## Resolução de problemas {#trouble}

O node não continua a funcionar depois de terminar a sessão
:   O Paxon termina com a sessão. Para o funcionamento permanente é necessário o [serviço](page:without-window#system-service).

**Estado do PaxNet** não aparece no menu
:   O PaxNet está desligado.

Um utilizador bloqueia o canal
:   Desligue-o em **Ligações** e limite-o na lista de bloqueio.
