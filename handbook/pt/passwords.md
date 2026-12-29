As BBS e os digipeaters autenticam utilizadores e sysops por métodos de desafio e resposta, para que a palavra-passe nunca seja transmitida
em claro. O Paxon calcula a resposta a partir da palavra-passe guardada.

## Sequência {#how}

Após um comando como `priv` ou `sys`, a estação remota envia um desafio, aqui segundo BayCom:

```
DB0ABC> 3 7 1 12 5
```

São pedidos os caracteres nas posições 3, 7, 1, 12 e 5 da palavra-passe. O Paxon envia-os de imediato, inseridos numa linha de caracteres
aleatórios.

## Registar uma palavra-passe {#add}

1. Escolha a estação remota em **Ferramentas › Estações**.
2. Na página **Palavras-passe**, clique em **Adicionar**.
3. Escolha o indicativo próprio. O SSID não é tido em conta.
4. Escolha **Tipo** e **Método**.
5. Introduza a palavra-passe; as maiúsculas, as minúsculas e os espaços são significativos.

![Uma palavra-passe para DB0XYZ](scene:station-password)

**Tipo**
:   **Utilizador** para o início de sessão como utilizador, **Sysop** para o de operador. Se só estiver registado um tipo, a
    palavra-passe vale para ambos.

**Método**
:   Determinado pela estação remota:

| Método | Desafio |
|---|---|
| `BayCom` | cinco posições na palavra-passe |
| `MD5` | sequência de caracteres entre parênteses retos: `[1234567890]`; a resposta é o hash MD5 da sequência e da palavra-passe |
| `DieBox` | data e hora do último início de sessão; a palavra-passe é uma tabela de 1620 caracteres |

::: since 4.0.4067
O método `Winlink` é o início de sessão em modo de terminal num gateway RMS. Depois de `login`, o gateway envia três posições na
palavra-passe, cada uma como um algarismo:

```
Login [718]:
```

O Paxon responde com os caracteres nas posições 7, 1 e 8 e três caracteres aleatórios, todos por ordem aleatória. Registe a palavra-passe da
conta Winlink em cada gateway que utilizar; o **Tipo** não tem importância.

A linha `;PQ:` na saudação do gateway destina-se a programas de correio como o Winlink Express. O Paxon não lhe responde.
:::

## Janela temporal da resposta {#when}

O Paxon só responde nas primeiras 20 linhas depois de estabelecida a ligação e nas três linhas que se seguem a um comando próprio: `sys`,
`sysop`, `priv`, `pw`, `password`, `passwd`, `login` ou `//sys`. Uma estação remota não pode, portanto, pedir respostas a qualquer momento.

## Resolução de problemas {#trouble}

O Paxon não responde
:   A palavra-passe tem de estar registada no indicativo da estação remota que consta da barra de estado e para o indicativo próprio em
    uso.

A estação remota recusa
:   Verifique o método e a grafia exata da palavra-passe.

::: warning
As palavras-passe estão guardadas sem cifra na base de dados de estações. Não entregue este ficheiro a terceiros. Numa
[cópia de segurança](page:backup) só são incluídas a pedido e cifradas.
:::
