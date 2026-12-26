O Paxon reconhece as listas de mensagens dos sistemas de BBS correntes. Nelas é possível marcar mensagens para ler ou eliminar; o Paxon
envia os comandos correspondentes.

## Pedir uma lista {#list}

Os comandos de listagem e leitura dependem do software da BBS:

| BBS | Lista | Ler |
|---|---|---|
| DieBox, OpenBCM, BayBox | `list paxon` | `read paxon 12` |
| FBB, BPQMail | `l` | `r 1234` |

## Marcar mensagens {#mark}

As linhas de lista reconhecidas têm um ponto na margem. Um clique marca a mensagem para ler, outro retira a marca.

![Uma lista na BBS: duas mensagens marcadas para ler, uma para eliminar](scene:mailbox-list)

Com o teclado:

1. `F11` coloca o cursor na última linha da lista mais recente.
2. `R` ou a barra de espaços marca para ler, `E` para eliminar; a mesma tecla retira a marca.
3. `Enter` envia os comandos para todas as mensagens marcadas.
4. `F11` volta ao fim.

`Ctrl` e `Seta para cima` ou `Seta para baixo` passa para a lista anterior ou seguinte. O menu de contexto contém as mesmas funções:
**Marcar mensagem para ler**, **Marcar mensagem para eliminar** e **Enviar comandos**.

É a BBS que decide se uma mensagem pode ser eliminada, em regra só as próprias.

## Guardar mensagens {#save}

1. Inicie a gravação com **Ficheiro › Guardar**.
2. Peça a mensagem.
3. Termine a gravação com **Guardar**.

Os ficheiros contidos em mensagens, por exemplo partes 7Plus, são reconhecidos pelo próprio Paxon, ver
[Receber ficheiros](page:receive-files) e [7Plus](page:seven-plus).

## Escrever mensagens {#write}

O comando habitual é `s` com o destinatário ou a rubrica; a BBS pergunta depois o título. O texto pode ser preparado na área de entrada com
`Ctrl` e `Enter`, ou enviado pela [caixa de diálogo de envio](page:send-files#text) juntamente com o comando e a marca de fim.

## Início de sessão com palavra-passe {#login}

O Paxon responde aos pedidos de palavra-passe segundo BayCom, MD5 e DieBox, ver [Palavras-passe](page:passwords).

::: tip
Se não aparecerem pontos na margem, o Paxon não conhece o formato da lista. Para o acrescentar basta uma mensagem, através da ligação no
fim desta página, com algumas linhas da lista e o nome do software da BBS.
:::
