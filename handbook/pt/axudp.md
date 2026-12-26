O AXUDP transmite tramas AX.25 em datagramas UDP pela Internet ou pela HAMNET. Cada dispositivo forma um percurso até uma estação remota, em
regra um digipeater.

## Estações remotas adequadas {#hardware}

| Software da estação remota | Nota |
|---|---|
| (X)NET | experimentado com 1.39 |
| LinBPQ e BPQ32 | experimentado; entrada pelo operador com `MAP` |
| FlexNet32 | experimentado, com o controlador AXUDP |
| `ax25ipd` no Linux | |
| Paxon NT e Paxon 3 | percurso direto entre dois terminais |

## Requisitos {#needs}

O operador da estação remota tem de registar o percurso do seu lado. É preciso trocar:

| Dados da estação remota | Os seus dados |
|---|---|
| endereço, por exemplo `axudp.example.org` | indicativo com SSID |
| porta UDP, habitualmente 10093 | porta UDP, se for pedida |
| | endereço fixo ou nome DNS dinâmico, se for pedido |

Muitos digipeaters aprendem por si o endereço de origem; nesse caso não é preciso indicar o seu endereço.

## Configurar {#setup}

1. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `AXUDP`.
2. Introduza o endereço e a porta em **Estação remota (endereço ou nome)**.
3. A porta local fica em 10093, salvo combinação em contrário.
4. Indique como nome o indicativo do digipeater; aparece na caixa de diálogo **Ligar**.
5. Clique em **OK** e depois em **Aplicar**.

![As propriedades de um dispositivo AXUDP](scene:axudp)

## Router e firewall {#router}

O Paxon envia a cada 25 segundos um datagrama vazio, para que a atribuição NAT no router se mantenha. Para ligações de saída isso é, em
regra, suficiente.

![Dois computadores atrás de routers, e onde pertence cada endereço](drawing:axudp)

Se a estação remota tiver de o alcançar a qualquer momento, é necessária no router uma redireção da porta UDP 10093 para o computador e,
além disso, uma autorização na firewall deste.

## Várias estações remotas {#several}

Cada estação remota tem um dispositivo próprio. Todos podem usar a mesma porta local; distinguem-se pelo endereço de origem.

## Definições {#settings}

| Definição | Significado |
|---|---|
| **Porta UDP remota** | porta de destino |
| **Porta UDP local** | porta de receção, a indicar na estação remota como porta de destino; abaixo de 1024 (por exemplo 93) é necessária no Linux uma [permissão](page:ipkiss#rights) |
| **Intervalo de keepalive em segundos (0 = não)** | intervalo dos datagramas vazios que mantêm aberta a atribuição NAT |

## Resolução de problemas {#trouble}

**Pronto**, mas sem resposta
:   O estado só indica que o socket está aberto. Se o monitor mostrar exclusivamente tramas enviadas, falta a entrada na estação remota,
    ou o endereço e a porta estão aí errados.

«Endereço … não encontrado»
:   Não é possível resolver o nome: verifique a grafia ou o acesso à rede.

«outro dispositivo já tem a estação remota …»
:   Dois dispositivos têm a mesma estação remota e a mesma porta local.

«Datagramas descartados por soma de verificação (FCS) errada»
:   Chegam à porta dados que não são AXUDP. Se forem casos isolados, não é problema.

::: warning
O AXUDP não tem autenticação. O Paxon só aceita datagramas do endereço registado, mas os endereços de origem podem ser falsificados.
:::
