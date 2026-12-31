Um *relay* serve de intermediário entre computadores que não se alcançam diretamente, por exemplo atrás de NAT, CGNAT ou numa rede móvel. O
computador do rádio e o portátil estabelecem ambos uma ligação de saída para o relay; não são precisos redireção de portas, DNS dinâmico nem
VPN. Na mesma rede basta o [caminho direto](page:lan).

![O computador do rádio e o portátil ligam-se ao relay por ligações de saída](drawing:relay)

## Requisitos {#needs}

- O Paxon está a funcionar no computador do rádio; ver [Funcionamento sem janela](page:without-window).
- Ambas as redes permitem HTTPS de saída (porta TCP 443).
- O core só inicia sessão no relay depois de este ser expressamente ativado.

## Configurar o computador do rádio {#radio-computer}

1. Clique no nome do computador, à direita na barra de menus, e escolha **Acessível a partir de outros computadores**.
2. Na página **Acesso**, ative a opção **Também pela Internet (relay)** e clique em **Aplicar**.
3. Espere até aparecer «Ligado ao relay» com o *ID do relay*.
4. Clique em **Autorizar um computador**, atribua um nome e clique em **Autorizar**.
5. Passe a linha de acesso para o portátil.

![A página «Acesso» com o relay ativado](scene:relay)

Está predefinido o relay público `wss://relay.paxon.app`. Outro endereço, por exemplo o de um [relay próprio](page:own-relay), introduz-se
depois de clicar em **Mais**.

::: tip
Ative o relay antes de autorizar computadores. A linha de acesso contém então o relay e o ID; num acesso dado anteriormente, estes faltam.
:::

## Configurar o portátil {#laptop}

1. Clique no nome do computador, à direita na barra de menus, e escolha **Adicionar outro computador**.
2. Cole a linha de acesso ou escolha com **Imagem QR** uma imagem do código.
3. Atribua um nome curto e clique em **OK**.

Se o portátil estiver por vezes na mesma rede, introduza também o endereço local em **À mão**. O Paxon tenta primeiro o endereço e depois o
relay.

Num acesso anterior à ativação do relay, **Relay** e **ID do relay** podem também ser acrescentados em **À mão**; ver
[Alterar o acesso](page:manage-access#change).

Sem instalação no portátil basta um browser; ver [A janela no browser](page:browser).

## Proteção de dados {#privacy}

A ligação é cifrada entre a janela e o core. O relay não conhece quaisquer chaves e não consegue ler nem indicativos, nem textos, nem
ficheiros. Trata:

- os endereços IP dos dois computadores,
- o ID do relay,
- o início e o fim de sessão no relay, o começo e a duração das sessões e a quantidade de dados,
- o nome e a versão dos programas dos dois lados e se provêm de uma versão publicada do Paxon.

Quem conhecer o ID do relay pode verificar se o core tem sessão iniciada, mas não o alcança sem chave. Os pormenores sobre o relay público
constam da respetiva [política de privacidade](https://paxon.app/pt/privacidade.html#relay).

## Limites do relay público {#limits}

| Grandeza | Limite |
|---|---|
| Sessões simultâneas por core | 8 |
| Velocidade por sessão e sentido | 256 kbit/s |
| Quantidade de dados por core e dia (UTC) | 200 MB |

Para a operação em packet, isto é suficiente; para grandes transferências de ficheiros entre os computadores é preferível o caminho direto.

## Resolução de problemas {#trouble}

«Não ligado ao relay»
:   A mensagem indica o motivo. Verifique o acesso à Internet, o DNS e o endereço do relay; este começa por `wss://`. O próprio core repete a
    tentativa.

«Não é possível chegar ao outro computador»
:   O computador do rádio não tem sessão iniciada no relay ou está desligado. Sem um modo de funcionamento em segundo plano, o Paxon
    termina aí com a última janela.

«O ID do relay não é válido»
:   O ID tem 26 caracteres. Copie-o da caixa de diálogo **Acessível a partir de outros computadores** do computador do rádio.
