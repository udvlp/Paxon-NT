O tipo de letra, as cores, os sons e as notificações aplicam-se à janela e são independentes dos dispositivos e das ligações.

## Letra e cores {#display}

**Ferramentas › Definições › Ecrã**:

![A página «Ecrã» das definições](scene:display)

**Tamanho da letra**
:   75 a 300 por cento para a consola, a área de entrada e o monitor, também com `Ctrl` e `+` ou `-`.

**Letra moderna**
:   Letra escalável; desmarcada, a letra de mapa de bits do Paxon 3.

**Aspeto**
:   **Claro**, **Escuro** ou **Como o sistema**.

As cores ajustam-se separadamente para **Saída**, **Entrada** e **Monitor**; **Exemplo** mostra uma pré-visualização. **Cores padrão**
repõe as predefinições.

## Barra de comandos {#toolbar}

**Ver › Barra de comandos** define as legendas: **Texto à direita**, **Texto em baixo** ou **Só ícones**.

## Sons {#sounds}

**Ferramentas › Definições › Sons**:

![A página «Sons» das definições](scene:sounds)

1. Escolha em **Evento** a ocasião, por exemplo «Ligação: estabelecida (de entrada)».
2. Escolha o **Som**: **nenhum**, **Altifalante do PC** ou **Ficheiro WAV**.

A atribuição de todos os sons constitui um **Esquema**, que pode ser guardado e trocado com **Guardar** e **Carregar**. Os sons diferentes
por estação estão na [base de dados de estações](page:stations#own).

## Notificações {#notifications}

**Paxon em segundo plano**, na mesma página, ativa para cada evento uma notificação do sistema operativo: ligações, fins de ligação,
falhas de ligação, `//ring`, texto recebido e transferências de ficheiros. Está predefinida para as ligações de entrada e para `//ring`. Um
clique nela mostra o canal.

No Linux é necessário o daemon de notificações do ambiente de trabalho; o macOS pergunta uma vez se o Paxon pode mostrar notificações.

Não aparece nenhuma notificação
:   Verifique nas definições do sistema a permissão para o Paxon e o modo «Não incomodar».

## Leitores de ecrã {#screen-reader}

::: since 4.0.4070
A janela e todos os diálogos podem ser lidos e usados com um leitor de ecrã: através de AT-SPI no Linux, com o VoiceOver no macOS e
através de UI Automation no Windows, por exemplo com o NVDA ou o Narrador. Enquanto o Paxon está em primeiro plano, é lido o texto novo
do canal mostrado, mas não o monitor. Não é preciso ativar nada no Paxon. No browser não funciona.
:::
