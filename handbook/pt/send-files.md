**Ficheiro › Enviar** transmite ficheiros e textos no canal escolhido, com um dos protocolos binários habituais ou como simples texto.

## Sequência {#steps}

1. Escolha o canal ligado e depois **Ficheiro › Enviar**.
2. Escolha **Ficheiro(s)** à esquerda e o protocolo à direita, depois **Seguinte**.
3. Reúna os ficheiros com **Adicionar**. Por baixo aparecem o tamanho e, se conhecida, a duração estimada: segundo a última transferência
   nesta ligação, caso contrário segundo a velocidade do canal de rádio (soundmodem, modems AATiS).
4. Clique em **Concluir**; os passos seguintes são opcionais.

![A caixa de diálogo de envio com a escolha do protocolo](scene:send)

Vários ficheiros são transmitidos um a seguir ao outro. O progresso está na [barra de estado](page:receive-files#progress), os ficheiros
em espera na **Fila de envio** da mesma caixa de diálogo. **Parar** na barra de comandos termina a transferência em curso.

Os ficheiros também podem ser arrastados do gestor de ficheiros para a consola, para um canal da barra ou para a caixa de diálogo de envio.

## Protocolos {#protocol}

Ambos os lados têm de suportar o protocolo:

| Protocolo | Características | Divulgação |
|---|---|---|
| **Didadit** | soma de verificação por bloco, retoma após interrupção | Paxon e outros terminais mais recentes |
| **YAPP** | somas de verificação (YappC) e retoma, se o outro lado as suportar | BPQMail e muitos programas fora da Alemanha |
| **AutoBin** | soma de verificação no fim, sem retoma | quase todos os terminais alemães, DieBox, OpenBCM |
| **7Plus** | codificação em texto com correção de erros para mensagens, ver [7Plus](page:seven-plus) | BBS |
| **GoText** | texto que o destinatário guarda como ficheiro | alguns terminais |
| **Texto** | sem protocolo | qualquer estação remota |

## Reduzir imagens {#picture}

A 1200 bit/s, o débito é, na melhor das hipóteses, de pouco mais de 100 bytes/s; uma fotografia de 3 MB levaria mais de sete horas.
**Reduzir imagem** converte a imagem escolhida antes do envio. **Lado maior** e **Qualidade** determinam o resultado; a pré-visualização e
a duração da transferência são atualizadas em conformidade.

![Uma fotografia é reduzida antes do envio](scene:shrink-picture)

O ficheiro original não é alterado. **Colar imagem** usa uma imagem da área de transferência.

## ZIP e divisão {#zip}

**Enviar como ZIP se assim ficar menor** comprime cada ficheiro em que compense. A estação remota tem de o descompactar.

**Dividir**, no passo seguinte, separa ficheiros grandes, por exemplo em partes de 10 kB (formato BinSplit). Após uma interrupção só é
preciso repetir as partes em falta. Na receção, o próprio Paxon junta essas partes.

## Enviar textos {#text}

1. Escolha no primeiro passo **Escrever texto** em vez de **Ficheiro(s)**.
2. Escreva ou cole o texto.
3. Para uma mensagem a uma BBS, introduza no passo seguinte, em **Texto antes**, o comando, por exemplo `s dl2abc Hello`, e em
   **Texto depois** a marca de fim `^Z`.
4. Clique em **Concluir**.

Ambos os textos podem ser guardados como **Modelos**. Neles, `%n` representa o nome do ficheiro, `%p` o número da parte e `%q` o número de
partes.

No último passo, os textos podem ser [assinados com PGP](page:pgp#sign).

## Resolução de problemas {#trouble}

A transferência não começa
:   O outro lado não conhece o protocolo ou desativou a receção automática.

**Concluir** está a cinzento
:   O canal não está ligado ou não foi escolhido nenhum ficheiro.
