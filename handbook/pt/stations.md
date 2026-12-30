A base de dados de estações contém, para cada estação remota, o nome, o tipo e notas, bem como as definições que para ela diferem das
gerais.

![A base de dados de estações com a entrada DB0XYZ](scene:stations)

## Criar entradas {#add}

1. Escolha **Ferramentas › Estações** ou **Estações** na barra de comandos.
2. Clique em **Adicionar** e introduza o indicativo.
3. Complete à direita os dados pretendidos; aplicam-se de imediato.

Uma entrada sem SSID aplica-se a todos os SSID do indicativo que não tenham entrada própria.

::: since 4.0.4062
Se houver uma ligação no canal ativo, a entrada da estação remota está selecionada ao abrir. Se não tiver nenhuma, o seu indicativo já
se encontra no campo de introdução depois de **Adicionar**.
:::

## Nome, tipo, notas {#general}

**Nome**
:   Substitui `%n` nos [textos](page:texts#placeholders) e aparece na dica de contexto do indicativo na consola. A própria estação remota
    pode registá-lo com `//name`.

**Tipo**
:   **Terminal**, **BBS**, **Node**, **Convers** ou **Cluster**. Com **Automático**, o Paxon deduz o tipo das primeiras linhas. Do
    tipo depende se os [comandos remotos](page:remote-commands) são executados e se os ficheiros são
    [recebidos automaticamente](page:receive-files#automatic). Se o reconhecimento for errado, defina-o aqui de forma fixa.

**Notas**
:   Texto livre, por exemplo frequência, operador e comandos.

**Firewall**
:   Comportamento perante ligações desta estação, ver [Ligações de entrada](page:incoming#per-station).

**Idioma**
:   Idioma em que o Paxon envia os seus textos a esta estação: saudação e despedida, enquanto não forem alteradas, e respostas a
    [comandos remotos](page:remote-commands). **Como o Paxon** é o idioma do programa. Os textos próprios ficam como estão.

::: since 4.0.4069
Uma alteração do **Tipo** tem efeito imediato, também numa ligação existente com exatamente este indicativo.
:::

## Definições diferentes {#own}

As restantes páginas correspondem às das definições gerais, mas aplicam-se só a esta estação:

- **Palavras-passe**: inícios de sessão a que o Paxon responde, ver [Palavras-passe](page:passwords).
- **Textos**: saudação e despedida próprias. Com **Enviar antes o texto padrão**, o texto geral é enviado primeiro.
- **Controlo remoto**: comandos permitidos.
- **Sons**: com **Som próprio**, sons diferentes, por exemplo ao estabelecer-se uma ligação.

## Remover entradas {#remove}

**Remover** elimina a estação com todos os dados, após confirmação. A base de dados faz parte de cada
[cópia de segurança](page:backup).
