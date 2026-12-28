O portátil mantém uma lista dos computadores com que trabalha; o computador do rádio, uma lista dos computadores que autoriza.

## Lista dos computadores {#list}

**Gerir**, no fim da lista na barra de menus, abre a caixa de diálogo **Gerir computadores**.

![A caixa de diálogo «Gerir computadores»](scene:manage-computers)

- **Nome curto** altera a designação na barra de menus.
- **Subir** e **Descer** definem a ordem.
- **Remover** elimina do portátil a entrada e a chave. No computador do rádio, o acesso mantém-se até aí ser bloqueado.
- **Alterar acesso** substitui o endereço, a chave e o relay.

## Alterar o acesso {#change}

É necessário após uma nova chave, um novo endereço ou a ativação posterior do relay:

1. Escolha o computador e clique em **Alterar acesso**.
2. Cole a nova linha de acesso ou altere os dados em **À mão**.
3. Clique em **OK**. O Paxon testa a ligação; se o computador do rádio não estiver acessível, **Aplicar mesmo assim** guarda o acesso sem
   teste.
4. Feche **Gerir computadores** com **OK**.

Se a alteração disser respeito ao computador em uso, tem efeito a partir do próximo arranque do Paxon.

## Computadores autorizados {#allowed}

No computador do rádio, **Acessível a partir de outros computadores** mostra em **Computadores autorizados** cada acesso dado, com a data da
última ligação.

- **Bloquear** desliga o computador de imediato e invalida a chave deste, também no relay.
- **Autorizar um computador** com um nome já existente cria uma chave nova; a antiga perde a validade.

Use um nome próprio para cada computador; não se distinguem maiúsculas de minúsculas. Assim é possível bloquear um aparelho perdido sem
renovar os restantes acessos.

::: since 4.0.4061
**Acessível a partir de outros computadores** abre-se também a partir do portátil enquanto este trabalha com o computador do rádio, cujo nome
aparece no título. O endereço de rede, o relay, os servidores KISS e AGWPE e os computadores autorizados são então os do computador do rádio.
Cada computador autorizado pode autorizar outros e bloqueá-los. Por isso, após a perda de um aparelho, verifique se a lista contém entradas
desconhecidas.

O Paxon pergunta antes de o portátil bloquear o seu próprio acesso:

- O endereço de rede ou o relay pelo qual está ligado é alterado ou desligado.
- O Paxon no computador do rádio deve terminar com a última janela ou de imediato.
- O seu próprio acesso é bloqueado ou recebe uma chave nova.

Para autorizar e bloquear computadores a partir do portátil, o core no computador do rádio precisa, no mínimo, da versão 4.0.4061. Os
serviços configuram-se no próprio computador do rádio.
:::

## Versões {#versions}

A janela e o core trocam as suas versões ao ligar-se. Versões diferentes trabalham em conjunto enquanto o protocolo coincidir. Caso contrário,
o Paxon indica as duas versões e o lado a atualizar. A janela só oferece dispositivos de um tipo mais recente se o core os conhecer; uma
janela mais antiga não os mostra.

| Core no computador do rádio | Procedimento |
|---|---|
| mais antigo do que a janela | o Paxon propõe a atualização do outro lado |
| mais recente do que a janela | [atualizar o Paxon no portátil](page:updates) |

## Atualizar o outro lado {#update}

Com um core mais antigo, aparece na barra de menus, à esquerda do computador, um botão realçado com «Core» e a versão do portátil. Um clique
nele atualiza o outro lado. «Atualizar …» na lista dos computadores faz o mesmo.

O computador do rádio transfere do GitHub a mesma versão que funciona no portátil, verifica a soma de verificação, instala-a e reinicia.
Fica inacessível durante alguns minutos; depois retoma as ligações de rádio.

::: since 4.0.4066
Enquanto o outro lado instala, o botão fica cinzento.
:::

| Instalação no computador do rádio | Atualização a partir do portátil |
|---|---|
| Pacotes Linux, core como serviço do computador | sim |
| Pacotes Linux, restantes modos de funcionamento | não; gestor de pacotes do computador do rádio |
| AppImage, macOS | sim |
| Windows, core como serviço do computador | sim |
| Instalador do Windows, restantes modos de funcionamento | só com uma janela aberta no computador do rádio |
| ZIP, `tar.gz` | não |

## Resolução de problemas {#trouble}

«O Paxon em … não se pode atualizar sozinho»
:   A mensagem indica o motivo, na maioria dos casos o tipo de instalação, segundo a tabela acima. Atualize o computador do rádio à mão.

«… falta o serviço PaxonCoreUpdate»
:   O serviço do Windows provém de uma versão mais antiga. Execute no computador do rádio, como administrador,
    `paxon-core --install-service --system`.

«… já tem esta versão ou uma mais recente»
:   A atualização já foi feita. O Paxon volta a ligar-se depois de o core reiniciar.
