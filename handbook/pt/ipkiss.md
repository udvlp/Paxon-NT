O IPKISS integra um TNC4e por Ethernet. Cada porta de rádio do TNC tem o seu próprio endereço IP e é no Paxon um dispositivo próprio. O
acesso ao canal está no TNC, a camada 2 no Paxon.

A implementação baseia-se em gravações e ainda não foi experimentada com nenhum TNC real; os relatos de experiências são bem-vindos.

## Aparelhos adequados {#hardware}

| Aparelho | Nota |
|---|---|
| TNC4e de DL4SAI e DL1GJI | com o programa `ipkiss`, até três portas de rádio |

Já os TNC série num adaptador de rede falam KISS sobre TCP e pertencem ao tipo de dispositivo [Direwolf](page:direwolf#hardware).

## Requisitos {#needs}

- TNC4e na mesma rede,
- endereço IP de cada porta de rádio,
- este computador como destino na configuração do TNC; é só para aí que este envia as tramas recebidas.

## Configurar {#setup}

1. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `IPKISS`.
2. Introduza em **Endereço do TNC** o endereço da porta de rádio.
3. Escolha em **Transporte** `AXUDP` ou `AXIP`, conforme a forma como o `ipkiss` é iniciado no TNC.
4. Clique em **OK**, crie da mesma forma as restantes portas de rádio e clique depois em **Aplicar**.

## Definições {#settings}

| Definição | Significado |
|---|---|
| **Transporte** | `AXUDP` com a porta UDP 93 ou `AXIP` |
| **Verificar a soma de verificação** | a desativar se o TNC funcionar com `ipkiss -c` |
| **TXDELAY**, **Persistência**, **Slottime**, **TXTAIL**, **Full duplex** | transmitidos ao TNC, por porta de rádio, uma vez por minuto e após um reset |

## Permissão {#rights}

`AXIP` exige em todos os sistemas a permissão para raw sockets, ver [AXIP](page:axip#rights). `AXUDP` só a exige no Linux, porque a porta 93
é inferior a 1024:

```
sudo setcap cap_net_bind_service+ep /usr/bin/paxon-core
```

A capability vale para todos os utilizadores do computador e tem de ser definida de novo após cada atualização. Reinicie depois o Paxon. Se
o Paxon funcionar [desde o arranque do computador](page:without-window#system-service), aplica-se em vez disso o procedimento com
`systemctl edit`, como em [AXIP](page:axip#rights), com `CAP_NET_BIND_SERVICE`.

## Resolução de problemas {#trouble}

**Pronto**, mas sem receção
:   O estado refere-se ao socket; o Paxon não deteta um TNC mudo. Assim que o TNC der sinal, o estado indica a versão deste e a velocidade
    do modem. Verifique no TNC se este computador está registado como destino.

«Datagramas descartados por soma de verificação (FCS) errada»
:   O TNC funciona com `ipkiss -c`. Desative **Verificar a soma de verificação**.
