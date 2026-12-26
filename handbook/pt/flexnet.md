O Paxon usa os canais de rádio de uma instalação PC/FlexNet (FlexNet32 de DK7WJ) no Windows. A camada 2 funciona no FlexNet; outras
aplicações FlexNet podem trabalhar em paralelo.

Em regra não compensa instalar o FlexNet só para o Paxon, pois este controla [diretamente](page:choose-device#have) a maioria dos modems e
TNC.

## Aparelhos adequados {#hardware}

Todos os aparelhos com um controlador para FlexNet32. Isto faz sentido para modems que o Paxon não suporta diretamente:

| Aparelho | Controlador FlexNet |
|---|---|
| Modem BayCom na porta série, 1200 baud | `SER12` |
| Modem BayCom na porta paralela, 9600 baud | `PAR96` |
| Placa USCC e adaptador EPP da BayCom | `USCC`, `EPP` |
| Modem YAM | `YAM` |

Estes controladores acedem diretamente ao hardware e, na maioria dos casos, não funcionam com adaptadores USB. Se ainda funcionam num
Windows atual, tem de ser verificado caso a caso.

## Requisitos {#needs}

- Windows; no Linux e no macOS, este tipo de dispositivo não está disponível,
- FlexNet32 com, pelo menos, um canal configurado. Não faz parte do Paxon.

## Configurar {#setup}

1. Verifique no FlexNet se os canais funcionam.
2. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `PC/FlexNet`.
3. Clique em **OK** e depois em **Aplicar**.
4. Confirme o pedido do Controlo de Conta de Utilizador para `paxon-flexnet.exe`.

O núcleo do FlexNet só pode ser carregado com direitos de administrador. Só o programa auxiliar os recebe, não o Paxon.

## Verificar {#check}

As **Propriedades** mostram a versão do FlexNet e, em **Canais**, os canais de rádio que também a caixa de diálogo **Ligar** oferece.

Se o FlexNet mantiver links próprios com digipeaters, é ele que faz o encaminhamento para destinos distantes. Escolha para isso o canal sem
número.

## Definições {#settings}

Exceto o [nome](page:devices#name), todos os parâmetros se ajustam no FlexNet. Não há página **AX.25** e o
[inspetor da ligação](page:ax25#inspector) só mostra uma parte dos valores.

## Resolução de problemas {#trouble}

«DLL não encontrada»
:   Falta `flxapi32.dll` na pasta do FlexNet. Reinstale o FlexNet, ou defina a variável de ambiente `flexnet` com a pasta deste e reinicie
    o Paxon.

«O FlexNet precisa de direitos de administrador; o pedido foi recusado»
:   Desligue o dispositivo em **Dispositivos**, clique em **Aplicar**, volte a ligá-lo e clique de novo em **Aplicar**.

«Programa auxiliar do FlexNet não encontrado»
:   Falta `paxon-flexnet.exe` na pasta do programa. Reinstale o Paxon.

«O FlexNet só está disponível no Windows»
:   Use um dos [outros tipos de dispositivo](page:choose-device#have).

A lista **Canais** está vazia
:   No FlexNet não está configurado nenhum canal.
