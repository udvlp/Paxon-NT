Mensagens e sintomas frequentes com as respetivas causas. O que é específico de um dispositivo está no fim da página deste.

## Arranque do programa {#start}

«O Paxon não consegue iniciar (…)»
:   Entre parênteses está a causa. **Abrir o registo** mostra as mensagens anteriores, **Tentar de novo** faz novo arranque. Se nenhum dos
    dois ajudar, crie um [pacote de diagnóstico](page:backup#diagnosis) e [comunique o erro](page:help#report).

«A instalação do Paxon está incompleta: falta …»
:   A janela precisa de um segundo programa na mesma pasta. Este não foi descompactado com ela, foi movido, ou um antivírus removeu-o.
    [Instale](page:install) o Paxon de novo.

«A pasta de dados … já está em uso»
:   Outro Paxon usa a mesma pasta, por exemplo na sessão de outro utilizador ou com um segundo ficheiro de definições na mesma pasta.
    Termine-o ou coloque o segundo [ficheiro de definições](page:reference#command-line) numa pasta própria.

«Neste computador já corre o Paxon numa versão mais recente»
:   No computador estão instaladas duas versões, por exemplo uma AppImage antiga ao lado de um pacote. Inicie a mais recente ou
    [atualize](page:updates) a mais antiga.

O Paxon arranca sem as suas definições
:   Não foi possível ler o ficheiro de definições. O Paxon pô-lo de lado como `paxon.toml.broken` e começa com as predefinições. Reponha uma
    [cópia de segurança](page:backup#restore) ou corrija o ficheiro e devolva-lhe o nome com o Paxon terminado.

## Estabelecimento da ligação {#connecting}

**A ligar...** sem resultado
:   O `SABM` fica sem resposta. Verifique no [monitor](page:monitor) se recebe a estação remota, depois a frequência, o desvio, o indicativo
    com SSID e o PTT.

«Falha de ligação. Desligado de …»
:   As tentativas esgotaram-se porque a estação remota deixou de confirmar.

«Ocupado. Desligado de …»
:   A estação remota recusou com `DM`: nenhum canal livre, SSID desconhecido ou acesso bloqueado.

«Nenhum dispositivo disponível.»
:   Em **Ferramentas › Definições › Dispositivos** não há nenhum dispositivo, ver [Escolha do dispositivo](page:choose-device).

«Todos os canais estão ocupados.»
:   Termine uma ligação ou aumente em **Ferramentas › Definições › Geral** o número de **Canais**.

«Nenhum SSID livre disponível.»
:   Com todos os SSID autorizados já existem ligações a esta estação remota. Autorize outros no indicativo.

## Dispositivos {#devices}

A causa está em **Ferramentas › Definições › Dispositivos**, na coluna **Estado**.

«Nenhuma porta indicada»
:   Escolha a porta série nas **Propriedades**.

«COM3: …» ou «/dev/ttyUSB0: …»
:   Não é possível abrir a porta; a seguir está a mensagem do sistema operativo. Ou a porta não existe, ou outro programa a está a ocupar
    (Windows: «Acesso negado»), ou no Linux falta a [permissão](page:devices#serial-ports).

«O TNC não responde»
:   Verifique a alimentação, o cabo, a velocidade e se o tipo de dispositivo corresponde ao firmware do TNC.

«… ocupada por outro dispositivo com outras definições»
:   Dois dispositivos usam a mesma porta com velocidades diferentes ou com handshake RTS/CTS diferente.

«Dispositivo de som … não encontrado»
:   A placa de som não está presente ou tem outro nome, ver [Soundmodem](page:soundmodem#trouble).

«Nenhuma estação remota indicada», «Endereço … não encontrado»
:   Verifique o endereço do dispositivo [AXUDP](page:axudp#trouble).

«O servidor não responde (verificar utilizador e palavra-passe)»
:   O servidor [AGWPE](page:agwpe#trouble) não está a funcionar ou exige início de sessão.

«KISS sobre TCP» não fica pronto
:   O Dire Wolf não está a funcionar, ou o seu `KISSPORT` não corresponde à porta introduzida, ver
    [KISS sobre TCP](page:direwolf#trouble).

## Operação {#daily}

Os caracteres acentuados aparecem errados
:   Mude para a ligação **Ligação › Conjunto de caracteres**, ver [Conjunto de caracteres](page:reading-writing#charset).

O próprio texto aparece em duplicado
:   A estação remota envia um eco. Desative **Ligação › Eco local**.

O monitor fica vazio
:   Verifique o filtro na barra de estado do monitor, depois o squelch, o nível e a porta do dispositivo.

`//help` fica sem resposta
:   A estação remota está classificada como BBS ou digipeater. Defina o tipo desta como **Terminal**, ver
    [Estações](page:stations#general).

Um ficheiro não é recebido
:   Ver [Receber ficheiros](page:receive-files#trouble).

No Linux, a janela é demasiado pequena ou demasiado grande
:   No Wayland vale a escala do ecrã, no X11 a resolução das letras `Xft.dpi` do ambiente gráfico (120 são 125 %, 192 são 200 %), sem ela
    100 %. A variável de ambiente `WINIT_X11_SCALE_FACTOR` fixa o fator, por exemplo `2`; com `randr`, este segue o tamanho do ecrã.
    `paxon.log` indica o fator e a sua origem.

## Perguntas gerais {#questions}

Funcionamento em paralelo com o Paxon 3
:   Os dois programas podem estar instalados e funcionar ao mesmo tempo, mas não usar a mesma porta. Ver
    [Mudança do Paxon 3](page:from-paxon3).

Licença
:   O Paxon NT é software livre, o código-fonte está no [GitHub](https://github.com/udvlp/Paxon-NT).

`paxon-core`
:   O processo que serve os dispositivos e as ligações. Arranca e termina com o programa.

Transmissão de dados para a Internet
:   Só através de dispositivos como [AXUDP](page:axudp), na procura de [novas versões](page:updates#automatic) e, se configurado, para um
    [Paxon noutro computador](page:remote-overview). O manual é aberto pelo seu browser.

Dispositivos móveis
:   A app Paxon Remote opera um Paxon noutro computador.

O Paxon no browser
:   A janela funciona também no browser de um computador e opera então um Paxon noutro computador; ver
    [A janela no browser](page:browser).

## Abreviaturas {#glossary}

AFSK, FSK
:   (Audio) Frequency Shift Keying. AFSK comuta tons de áudio (300 e 1200 bit/s), FSK segundo G3RUH comuta diretamente a portadora
    (9600 bit/s).

DAMA
:   Demand Assigned Multiple Access: o digipeater atribui o canal às estações por polling.

DCD
:   Data Carrier Detect, a deteção de um canal ocupado.

FEC
:   Correção de erros sem retorno, no packet radio FX.25 e IL2P.

FRACK, T1
:   Tempo de espera por uma confirmação até à repetição.

HAMNET
:   Rede IP dos radioamadores em percursos de rádio próprios.

Maxframe
:   Número máximo de tramas I não confirmadas.

Persistência, slottime
:   Acesso ao canal segundo a p-persistência: com o canal livre, emite-se com a probabilidade (persistência + 1) / 256; caso contrário,
    volta a decidir-se depois de um slottime.

SRTT
:   Smoothed Round Trip Time, tempo de ida e volta suavizado; o Paxon deduz dele o T1.

TXDELAY, TXTAIL
:   Tempo entre a comutação do emissor e a primeira trama, e tempo depois da última.

## Comunicar erros {#report}

1. Anote a versão em **Info › Acerca de**.
2. Guarde em **Ficheiro › Cópia de segurança** um [pacote de diagnóstico](page:backup#diagnosis).
3. Descreva no [GitHub](https://github.com/udvlp/Paxon-NT/issues) os passos, o comportamento esperado e o verificado, bem como o texto exato
   da mensagem.

O pacote de diagnóstico contém indicativos e endereços e não deve ser incluído numa comunicação pública. Mencione apenas que está
disponível.
