O Paxon reconhece o início de uma transferência pelo cabeçalho do protocolo e guarda o ficheiro na pasta de receção.

## Progresso {#progress}

A barra de estado mostra a barra de progresso, o nome do ficheiro e o tamanho:

![Está a chegar um ficheiro: 42 por cento](scene:transfer#marks)

A barra (1) pertence ao canal escolhido; as transferências noutros canais prosseguem independentemente dela. No fim, o Paxon toca um som e
indica na consola onde guardou o ficheiro. **Parar** na barra de comandos termina a receção.

## Pasta de receção {#folder}

A pasta está em **Ferramentas › Definições › Ficheiros**, em **Receção**; está predefinida a pasta de transferências. Os ficheiros
existentes não são substituídos; um com o mesmo nome passa a chamar-se, por exemplo, `Antenna (1).jpg`.

## Receção automática {#automatic}

São reconhecidos Didadit, YAPP, AutoBin, 7Plus e GoText. Na mesma página define-se quando começa a receção:

| Definição | Significado |
|---|---|
| **sempre** | com qualquer estação |
| **exceto BBS/nodes** | só com terminais, não com BBS e digipeaters |
| **nunca** | a receção não começa |

O que conta é o tipo da estação, reconhecido pelo Paxon ou definido por si na [base de dados de estações](page:stations#general).

## Retoma após interrupção {#resume}

Os ficheiros incompletos de Didadit e YAPP ficam guardados 30 dias. Se o mesmo ficheiro for enviado de novo, a transferência continua no
ponto em que parou; com YAPP, o outro lado tem de o suportar. O AutoBin recomeça sempre do início.

## Ficheiros divididos {#parts}

O Paxon junta os ficheiros divididos assim que tiver todas as partes. O mesmo se aplica ao 7Plus, incluindo a
[correção de erros](page:seven-plus#damaged).

## Resolução de problemas {#trouble}

Aparecem dados binários na consola
:   A receção não foi iniciada. Verifique **Receção automática** e o tipo da estação, e peça que o ficheiro seja enviado de novo.

A transferência emperra
:   Verifique o percurso no [monitor](page:monitor) ou no [inspetor da ligação](page:ax25#inspector). `REJ` frequentes e tramas I
    repetidas indiciam erros de transmissão ou colisões.

::: warning
As somas de verificação protegem a transferência, não o conteúdo. Abra programas e documentos apenas de origem fidedigna.
:::
