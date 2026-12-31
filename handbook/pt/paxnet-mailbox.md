::: since 4.0.4069
O PaxNet tem uma BBS própria. É local: as mensagens ficam no node, não há store and forward. Usa-se como a DieBox e os textos são em inglês.
Também é possível [integrar](page:paxnet-local) outra BBS, mesmo em simultâneo.
:::

## Acesso {#enter}

`MAILBOX` no prompt do node leva à BBS, abreviado `M` ou `MAIL`, tal como `BBS`. Se ela tiver um SSID próprio, basta um connect para este, no prompt `C -7`.

```
=>mail

DB0XYZ Mailbox  Logins: 12
Hello Tom, last login 28.12.26 19:40
1 new message for you, 1 on boards

() DL1ABC de DB0XYZ>c

    #  Call   File    Nr. Date     @MBX   Bytes #LT Title
    1  DL2XYZ > ALL.....1 30.12.26 DB0XYZ  1204 090 Antena nova
    2  DL2XYZ > DL1ABC..4 30.12.26 DB0XYZ   412 180 Encontro na sexta

() DL1ABC de DB0XYZ>r dl1abc 4
```

Se houver correio à espera, o node avisa no connect e, enquanto estiver no prompt, a cada mensagem nova:
`*** 1 new message for you, MAIL shows it`

- Basta a primeira letra de um comando; `;` separa vários comandos numa linha.
- Uma linha vazia interrompe uma saída longa.
- O Paxon reconhece as listas: as mensagens podem ser [marcadas](page:mailbox#mark) nelas.

## Ler {#read}

| Comando | Efeito |
|---|---|
| `CHECK` | o que há de novo desde o último `QUIT`, o mais recente primeiro |
| `C 10`, `C 2-`, `C 3-7` | contado a partir da mensagem mais recente, no máximo 50 linhas |
| `C < antena` | com este texto no remetente, no quadro ou no título |
| `LIST` | mensagens para si ou do quadro atual |
| `L ALL 20-` | quadro ALL a partir do número 20 |
| `L ALL < texto` | com este texto no remetente ou no título; `L ALL + < texto` procura nas próprias mensagens |
| `READ` | todas as mensagens para si ou do quadro atual |
| `R ALL 12` | número 12 do quadro ALL; seguido de `+` com todos os dados, de `&2000` a partir do byte 2000 |
| `DIR` | quadros com a duração em dias; `DIR ALL` mostra o número de mensagens, `DIR INFO` as descrições |

`LIST`, `READ` e `ERASE` tornam atual o quadro indicado; este aparece então entre parênteses no prompt, e basta `R 3-5`. Os intervalos são `7`,
`3-9`, `20-` e `-5`.

## Escrever {#send}

| Comando | Efeito |
|---|---|
| `S DL1ABC Encontro na sexta` | `SEND`: mensagem pessoal para DL1ABC |
| `S ALL Antena nova` | mensagem para todos no quadro ALL |
| `S ALL #7 Field day` | o mesmo, durante 7 dias no máximo |
| `REPLY` | resposta ao remetente da última mensagem lida; `REP ALL 12` responde a essa |
| `ERASE` | apaga todas as mensagens para si ou as suas no quadro atual; `E ALL 12` só essa |
| `UNERASE` | recupera o que apagou desde a última limpeza |
| `T ALL 12 > VENDA` | `TRANSFER`: move uma mensagem sua para outro quadro ou para um indicativo |

Sem título, a BBS pergunta por ele. O texto termina com Ctrl+Z ou com uma linha que contém apenas `***END`. Só está guardado quando a BBS o
comunica: `Message stored: DL1ABC 4, 412 bytes.` Se a ligação cair antes, a mensagem perde-se.

Em vez do texto, a BBS aceita um ficheiro com AutoBIN e devolve-o da mesma forma na leitura, ver [Enviar ficheiros](page:send-files). `7Plus`
segue como texto normal.

::: warning
Na BBS, só o remetente, o destinatário e o sysop veem uma mensagem pessoal. Via rádio segue em claro, e ninguém verifica os indicativos: nada
de confidencial deve lá ficar.
:::

## Outros comandos {#others}

| Comando | Efeito |
|---|---|
| `NAME Tom` | nome para a saudação |
| `USERS` | estações na BBS; `U DL2XYZ` mostra a última visita |
| `MSG DL2XYZ Olá` | uma linha para uma estação que esteja na BBS ou no prompt do node |
| `INFO` | texto do operador |
| `HELP` | lista dos comandos; `H READ` explica um |
| `QUIT` | sai da BBS; tudo conta como visto |
| `BYE` | também sai, mas o que é novo continua novo |

Depois de um connect para o SSID da BBS, `QUIT` e `BYE` desligam; caso contrário, levam de volta ao prompt do node.

::: since 4.0.4070
| Comando | Efeito |
|---|---|
| `USERS *` | todas as ligações do node, como `USERS` no seu prompt |
| `VERSION` | versão do node |
| `CONVERS 7` | sai da BBS como `QUIT` e passa para o [convers](page:convers), aqui no canal 7 |
| `WIDTH 60` | colunas do seu ecrã: as listas são cortadas a essa largura |
| `CHARSET utf8` | conjunto de caracteres do seu ecrã, para as linhas de `MSG`; as mensagens ficam como foram escritas |

Estas palavras só valem escritas por extenso, tal como `EXIT` como `QUIT`, `TALK` como `MSG` e `WHO` como `USERS`; uma `/` antes delas não
atrapalha. `WIDTH` e `CHARSET` valem para [todo o node](page:paxnet-visitor#others). O número pode seguir diretamente a letra: `R12`,
`L5-9`, `E3`.

A BBS responde na forma do [prompt](page:paxnet-visitor#prompt). `HELP` e a resposta a uma linha vazia mostram que letras de um comando
bastam.
:::

## Configurar {#setup}

1. Escolha **Ferramentas › PaxNet** e a página **BBS**.
2. Assinale **Ligar a BBS**.
3. Introduza os quadros.
4. Clique em **OK**.

![A página «BBS» com três quadros](scene:mailbox-settings)

Cada linha é um quadro, `nome [dias] [S] descrição`:

| Linha | Efeito |
|---|---|
| `ALL 90 Tudo para todos` | as mensagens ficam 90 dias, que é também o valor predefinido |
| `SYSOP 0 S Do sysop` | ficam sem limite, e só o sysop escreve lá |

O nome tem no máximo 8 letras, algarismos, `-` e `_` e não pode ser um indicativo. Os utilizadores não criam quadros.

| Definição | Significado |
|---|---|
| **SSID próprio** | SSID do intervalo do PaxNet que leva diretamente à BBS; o primeiro fica para o node. Uma estação com `LOCAL` sob o mesmo SSID tem precedência |
| **Guardar as lidas**, **Guardar as não lidas** | dias que as mensagens pessoais ficam, 0 = sem limite |
| **Tamanho da mensagem** | em kB, de 1 a 1000 |
| **Mensagens por estação e dia** | o que uma estação pode escrever em 24 horas, 0 = sem limite |
| **Tamanho total** | em MB; uma vez atingido, a BBS não aceita mais nada |

O PaxNet elimina todos os dias, depois das 4 horas, o que expirou ou foi apagado. O número de mensagens está no
[estado do PaxNet](page:paxnet-operation#status). Um [beacon](page:beacon-aprs#variables) com a variável `%M` indica as estações que têm correio.

## Sysop {#sysop}

Quem iniciou sessão no node como [sysop](page:paxnet-sysop) também o é na BBS; `SYSOP` serve igualmente lá. O sysop lê e apaga tudo.

| Comando | Efeito |
|---|---|
| `D USER` | utilizadores da BBS |
| `SETL ALL 3-5 #30` | `SETLIFETIME`: estas mensagens ficam 30 dias, com `#0` sem limite |
| `KILL DL1ABC` | remove uma estação com todas as mensagens dela e para ela |

Os quadros alteram-se no prompt do node com `READ R` e `WRITE R`.

## Resolução de problemas {#trouble}

`*** no such board`
:   O quadro não existe. `DIR` mostra os que há.

`*** a local mailbox: nothing goes on to`
:   A seguir ao destinatário está `@` com outra BBS. Nada é reencaminhado para lá, e nada foi guardado.

`*** the mailbox is full`
:   **Tamanho total** foi atingido.

O connect para o SSID da BBS leva ao prompt
:   A BBS está desligada, ou em **SSID próprio** está outro.
