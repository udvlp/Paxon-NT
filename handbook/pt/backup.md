Uma cópia de segurança reúne num ficheiro as definições, a base de dados de estações, os sons e as chaves PGP das estações. Pode ser
reposta em qualquer sistema operativo suportado.

## Fazer uma cópia {#make}

![A caixa de diálogo «Cópia de segurança»](scene:backup)

1. Escolha **Ficheiro › Cópia de segurança**.
2. Defina o que mais incluir:
    - **Incluir os textos dos canais**: conteúdo das consolas.
    - **Incluir palavras-passe e chaves, cifradas**: exige uma palavra-passe para a cópia. Sem esta palavra-passe perdem-se apenas os dados
      de acesso, o restante conteúdo continua legível.
3. Clique em **Fazer cópia** e escolha onde a guardar.

Sem a segunda opção, a cópia não contém palavras-passe.

::: since 4.0.4069
Com a BBS integrada surge também **Incluir as mensagens da BBS**. As mensagens de outros não devem ir parar às mãos de terceiros.
:::

## Repor uma cópia {#restore}

1. Escolha **Ficheiro › Cópia de segurança** e clique em **Repor**.
2. Escolha o ficheiro. O Paxon mostra a data e o conteúdo.
3. Se for caso disso, introduza a palavra-passe da cópia e clique em **Abrir**.
4. Escolha as partes a adotar e clique em **Repor**.

O Paxon termina todas as ligações e reinicia. O estado anterior, com as suas palavras-passe, fica guardado na pasta `Backups`, ao lado das
definições, e pode ser reposto da mesma forma.

As chaves com que outros computadores acedem a este são uma opção à parte. Adote-as apenas se o computador substituir o da cópia; dois
computadores com as mesmas chaves perturbam-se mutuamente.

::: tip
Depois da mudança para outro computador, verifique as portas série e as placas de som em **Ferramentas › Definições › Dispositivos**; em
regra, os nomes mudam.
:::

## Pacote de diagnóstico {#diagnosis}

O **Pacote de diagnóstico**, na mesma caixa de diálogo, contém registos, versões, nomes e tamanhos dos ficheiros do Paxon e as definições
sem palavras-passe nem chaves, mas com indicativos e endereços. Entregue-o apenas de forma seletiva.

## Pasta de dados {#folders}

| Sistema | Pasta |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

Termine o Paxon antes de alterar ficheiros à mão nesta pasta. O conteúdo está descrito em [Pastas e ficheiros](page:reference#files).
