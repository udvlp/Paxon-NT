Em **Ferramentas › Definições › Textos** estão os textos que o Paxon envia automaticamente, em resposta a comandos remotos ou ao premir uma
tecla.

## Lista {#which}

| Texto | Enviado |
|---|---|
| **Saudação** | depois de estabelecida uma ligação de entrada |
| **Saudação (ausente)** | em vez dela, enquanto nem uma janela nem o Paxon Remote estiver ligado ao Paxon; vazio: **Saudação** |
| **Despedida (//Q)** | com `//quit` |
| **Informação sobre a estação (//I)** | com `//info`: são habituais a localização, o equipamento e a antena |
| **Novidades (//NE)** | com `//news` |
| «Bloco de texto 1» a «Bloco de texto 10» | ao [premir uma tecla](page:reading-writing#macros) |

Os outros textos vazios não são enviados; a `//info` e `//news` segue-se então uma nota correspondente.

O campo de introdução só quebra as linhas longas no ecrã. Os fins de linha e as linhas vazias são enviados tal como foram introduzidos com a
tecla Enter.

## Marcadores {#placeholders}

`%n` representa o nome da estação remota na [base de dados de estações](page:stations) ou, na sua falta, o indicativo, `%%` um sinal de
percentagem.

## Textos por estação {#per-station}

1. Escolha a estação em **Ferramentas › Estações** e a página **Textos**.
2. Escolha o texto e introduza a versão diferente.
3. **Enviar antes o texto padrão** determina se o texto geral vem antes ou é substituído.

## Letras acentuadas e comprimento {#style}

Salvo outra definição, os textos são enviados em Windows-1252. Os terminais com outro conjunto de caracteres mostram mal as letras
acentuadas; para eles, a opção segura são letras sem acento.

Um ecrã com 2000 caracteres ocupa o canal durante cerca de 15 segundos a 1200 bit/s, sem contar com confirmações e repetições. Mantenha os
textos enviados automaticamente curtos em conformidade.
