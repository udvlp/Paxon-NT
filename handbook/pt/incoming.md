O Paxon aceita ligações dirigidas a todos os indicativos próprios. Esta página descreve a sequência, a filtragem por indicativo e a
saudação.

## Sequência {#what-happens}

Uma ligação de entrada ocupa o próximo canal livre. O Paxon toca o som definido, mostra uma notificação se estiver em segundo plano e envia
a saudação.

Se nenhum canal estiver livre, o Paxon comunica-o a quem chama e desliga. As ligações de saída também precisam de um canal livre; o número
de canais está em **Ferramentas › Definições › Geral**.

## Aceitar, ignorar, recusar {#firewall}

Na mesma página, **Ligações de entrada**, na área **Firewall**, define o comportamento geral:

![A página «Geral» das definições](scene:incoming)

| Definição | Comportamento |
|---|---|
| **aceitar** | a ligação é aceite (predefinição) |
| **ignorar** | sem resposta; quem chama fica até ao fim do seu tempo limite |
| **recusar** | resposta com `DM`, quem chama recebe «Ocupado» |

A filtragem é feita exclusivamente pelo indicativo, independentemente da firewall do sistema operativo.

## Exceções para determinadas estações {#per-station}

Uma entrada na base de dados de estações tem precedência sobre a definição geral.

1. Escolha a estação em **Ferramentas › Estações** ou crie-a com **Adicionar**.
2. Ative a opção **Firewall** na página **Geral**.
3. Escolha por baixo o comportamento.

Uma entrada sem SSID aplica-se a todos os SSID que não tenham entrada própria. Assim é possível, por exemplo, recusar em geral e permitir
o acesso só a estações escolhidas.

## Saudação {#greeting}

O texto **Saudação** em **Ferramentas › Definições › Textos** é enviado depois de estabelecida a ligação. `%n` representa o nome da
[base de dados de estações](page:stations) ou, na sua falta, o indicativo.

```
Olá %n, aqui a Anna em Example Town, JO40. Chamar com //ring
```

**Saudação (ausente)** é enviada enquanto o Paxon funcionar em segundo plano e não estiver ligada nenhuma janela, nem sequer noutro
computador, nem nenhum Paxon Remote. Se o texto estiver vazio, aplica-se também aí a saudação normal.

## Controlo remoto {#remote}

Com comandos como `//help` ou `//ring`, quem chama pode obter informações ou chamá-lo ao computador. Que comandos são permitidos está em
[Comandos remotos](page:remote-commands).

::: tip
Um som próprio para uma determinada estação define-se em **Ferramentas › Estações**, na página **Sons**.
:::
