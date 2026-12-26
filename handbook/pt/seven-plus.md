O 7Plus codifica ficheiros binários como texto, para que possam ser depositados e reencaminhados como mensagens em BBS. O Paxon contém
codificador, descodificador e correção de erros; não é necessário nenhum programa externo.

## Receber {#receive}

Leia as mensagens com as partes por qualquer ordem, de preferência através das [marcas na lista](page:mailbox#mark). As partes têm as
extensões `.p01`, `.p02` e assim por diante, um ficheiro não dividido `.7pl`.

O Paxon guarda as partes na pasta de receção e indica as que ainda faltam. Com a última, descodifica o ficheiro, comunica «Ficheiro 7Plus
descodificado» e elimina as partes.

Ambas as coisas podem ser desativadas em **Ferramentas › Definições › Ficheiros**: **Juntar as partes automaticamente** e **Eliminar as
partes depois** (`decode_7plus` e `delete_7plus_parts` em `[files]` no `paxon.toml`).

## Correção de erros {#damaged}

Cada linha tem uma soma de verificação. O próprio Paxon corrige caracteres errados isolados. Se faltarem linhas ou não for possível
corrigi-las, escreve um *relatório de erros* (`.err`):

1. Envie o relatório de erros como mensagem ao remetente do ficheiro.
2. Este gera a partir dele um *ficheiro de correção* (`.cor`) com as linhas em falta.
3. Leia o ficheiro de correção. O Paxon completa as linhas e descodifica o ficheiro.

Até lá, as partes têm de ficar na pasta de receção. O relatório de erros e o ficheiro de correção correspondem aos do 7PLUS 2.25.

## Enviar {#send}

1. No canal da BBS, escolha **Ficheiro › Enviar** e o protocolo **7Plus**.
2. Escolha o ficheiro, no máximo de 8 MB.
3. No passo seguinte, introduza em **Texto antes** o comando de envio, por exemplo `s pictures@dl %n (%p/%q)`, e em **Texto depois** a
   marca de fim `^Z`. Assim, cada parte torna-se uma mensagem própria. Ambos estão também em **Modelos**.
4. Clique em **Concluir**.

A sintaxe do comando de envio depende do software da BBS.

## Gerar um ficheiro de correção {#correction}

Se receber um relatório de erros sobre um ficheiro que enviou, o Paxon gera o ficheiro de correção e propõe enviá-lo. Para isso, o ficheiro
original tem de estar no mesmo sítio e sem alterações.

::: tip
Numa ligação direta entre dois terminais é preferível o Didadit: transmite em binário, portanto com menos overhead, e consegue retomar
transferências.
:::
