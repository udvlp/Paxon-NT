Funções da consola e da área de entrada, gravação, blocos de texto e conjuntos de caracteres.

## Enviar {#input}

`Enter` envia a linha em que está o cursor. As linhas enviadas ficam na área de entrada e podem ser enviadas de novo.

- `Ctrl` e `Enter`: nova linha, sem enviar.
- `Ctrl`, `Shift` e `Enter`: enviar a linha sem o CR final.
- `^` e uma letra: carácter de controlo, por exemplo `^Z` (0x1A) como marca de fim de uma mensagem em muitas BBS.

As linhas coladas a partir da área de transferência só são enviadas com `Enter`.

## Andar para trás {#scroll}

A roda do rato, a barra de deslocamento e `Page Up` percorrem a consola. O texto novo não desloca a vista entretanto. `F11` salta para o
fim e para a área de entrada; `Tab` e `Shift` e `Tab` alternam entre as áreas.

![Consola, área de entrada e monitor](scene:main-connected)

## Procurar e copiar {#find}

**Editar › Procurar** (`Ctrl` e `F`) procura na área ativa, `Ctrl` e `G` salta para a ocorrência seguinte. O texto selecionado copia-se
com `Ctrl` e `C`. **Editar › Limpar janela de saída** esvazia a consola do canal após confirmação.

## Gravar num ficheiro {#save}

**Ficheiro › Guardar** escreve num ficheiro, a partir desse momento, todo o texto do canal, até **Guardar** ser escolhido de novo. A barra
de estado mostra o nome do ficheiro. É possível acrescentar a um ficheiro existente.

Se houver texto selecionado, o comando guarda apenas a seleção.

## Blocos de texto {#macros}

É possível atribuir dez textos a teclas, em **Ferramentas › Definições › Textos**, a partir de «Bloco de texto 1 (Ctrl+1)».

1. `Ctrl` e `1` a `9` envia o bloco imediatamente.
2. `Ctrl`, `Shift` e `1` a `0` insere-o na área de entrada.

O décimo bloco só está acessível pela segunda via, porque `Ctrl` e `0` repõe o tamanho da letra.

## Eco local {#echo}

O próprio Paxon mostra o texto enviado. Se a estação remota enviar um eco, desative **Ligação › Eco local** para este canal.

## Hora {#timestamp}

**Hora** em **Ferramentas › Definições › Geral** antepõe ao texto a hora de receção. Independentemente disso, a dica de contexto na margem
esquerda da linha mostra-a.

## Conjunto de caracteres {#charset}

Na receção, o Paxon reconhece a codificação por si. Para o envio aplica-se **Ligação › Conjunto de caracteres**, por ligação:

| Escolha | Utilização |
|---|---|
| **Latin-1** | predefinição; BBS e terminais mais antigos (Windows-1252) |
| **UTF-8** | software atual |
| **Automático** | UTF-8, assim que a estação remota o usar |

## Tamanho da letra {#zoom}

`Ctrl` e `+` ou `-` altera o tamanho da letra na consola, na área de entrada e no monitor, `Ctrl` e `0` repõe-no. O tipo de letra e as
cores estão em [Aspeto e sons](page:look-sound).
