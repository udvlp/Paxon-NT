O acesso de utilizadores AXUDP aceita estações de qualquer endereço sem estarem introduzidas: para um digipeater a que os utilizadores
chegam pela Internet ou pela HAMNET. Um link com uma estação remota fixa é, pelo contrário, um dispositivo [AXUDP](page:axudp).

## Estações remotas adequadas {#hardware}

Qualquer programa que envie AXUDP com soma de verificação (FCS) e receba as respostas na mesma porta UDP, por exemplo:

| Software da estação remota | A introduzir aí |
|---|---|
| Paxon NT | um dispositivo [AXUDP](page:axudp) com o endereço e a porta UDP do acesso, com keepalive |

Até agora, o acesso só foi experimentado com o Paxon NT.

## Requisitos {#needs}

- um endereço fixo ou um nome DNS dinâmico,
- no router, uma redireção da porta UDP local para o computador e, além disso, uma autorização na firewall deste.

Os utilizadores não precisam de nenhuma das duas coisas: as respostas vão para o endereço e a porta de onde veio a sua última trama, e assim
passam pelo router deles.

## Configurar {#setup}

1. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `AXUDP acesso de utilizadores`.
2. A porta local fica em 10093, salvo combinação em contrário.
3. Clique em **OK** e depois em **Aplicar**.
4. Comunique aos utilizadores o endereço, a porta UDP e o indicativo do digipeater.

É possível um acesso de utilizadores por porta UDP local. Os dispositivos AXUDP com estação remota fixa podem usar a mesma porta: o que vem
de um dos seus endereços vai para o seu dispositivo, tudo o resto para o acesso de utilizadores.

## Definições {#settings}

| Definição | Significado |
|---|---|
| **Porta UDP local** | porta de receção, que os utilizadores introduzem como porta de destino |
| **Passar as tramas entre estas estações também diretamente** | as tramas para um indicativo conhecido vão também diretamente para a sua estação; sem esta definição, os utilizadores só ouvem o digipeater |

::: since 4.0.4074
As estações também podem iniciar aí sessão com indicativo e palavra-passe: [Início de sessão no acesso de utilizadores AXUDP](page:paxnet-ports#login).
:::

## Atribuição dos indicativos {#calls}

Para cada indicativo com o seu SSID, o Paxon memoriza o endereço e a porta da última trama. Conta a estação que a enviou: o último
digipeater com o bit H ativo, senão a origem.

| Trama | Vai para |
|---|---|
| para um indicativo conhecido | o seu último endereço |
| SSID desconhecido | todas as estações do mesmo indicativo com outro SSID |
| trama UI para um indicativo desconhecido, por exemplo um beacon | todas as estações com um sinal de vida nos últimos 15 minutos |
| outra trama para um indicativo desconhecido | ninguém |

- Qualquer datagrama é um sinal de vida, também um keepalive vazio.
- Após 24 horas sem sinal de vida, uma estação é esquecida. A atribuição mantém-se após um reinício.
- Guardam-se no máximo 1000 estações, 32 por endereço IP; a partir daí desaparecem as que estão caladas há mais tempo.
- Durante uma ligação, um indicativo só muda de endereço quando o antigo está calado há 60 segundos.

## Resolução de problemas {#trouble}

**Pronto**, mas nenhuma estação conhecida
:   Não chega nada: verifique a redireção da porta, a firewall e os dados introduzidos pelos utilizadores.

Uma ligação a um utilizador fica sem resposta
:   Um utilizador só fica conhecido por uma trama sua, por exemplo uma ligação ou um beacon. Sem keepalive, o router dele volta a fechar o
    caminho ao fim de pouco tempo.

«outro dispositivo já é aí o acesso de utilizadores»
:   Dois acessos de utilizadores têm a mesma porta UDP local.

::: warning
O AXUDP não tem autenticação. Sem início de sessão, qualquer pessoa no acesso de utilizadores pode enviar com qualquer indicativo e receber as suas tramas. Não
conceda aí direitos só pelo indicativo.
:::
