O Paxon NT sucede ao Paxon 3 e pode ser instalado em paralelo. No primeiro arranque no Windows, adota as definições e a base de dados de
estações deste.

## Dados adotados {#taken}

- indicativos próprios, canais, apresentação, cores e filtros do monitor,
- dispositivos com os seus parâmetros,
- pastas, textos, controlo remoto e sons,
- base de dados de estações com nomes, palavras-passe e notas,
- posições das janelas e últimas estações chamadas.

Isto acontece uma única vez; o Paxon 3 não é alterado. As alterações aí feitas mais tarde já não são transferidas. Os dois programas
não podem ocupar a mesma porta série ao mesmo tempo.

## Mudança para outro computador {#other-system}

1. Instale o Paxon NT no computador antigo e inicie-o uma vez, para que adote os dados do Paxon 3.
2. Faça com **Ficheiro › Cópia de segurança** uma cópia que inclua as palavras-passe.
3. Reponha-a no computador novo, ver [Cópia de segurança e mudança](page:backup).

Verifique depois as portas em **Ferramentas › Definições › Dispositivos**: no Linux, `COM3` passa a ser, por exemplo, `/dev/ttyUSB0`.

Se o Paxon NT não funcionar no computador antigo, exporte com o `regedit` a chave `HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon` como
`paxon3.reg` e importe-a no computador novo com `paxon --import-reg paxon3.reg`, no Windows com o caminho completo
`"C:\Program Files\Paxon\paxon.exe"`. A base de dados de estações não está incluída nesta exportação.

## Diferenças {#different}

| Paxon 3 | Paxon NT |
|---|---|
| só Windows | Linux, macOS e Windows |
| placa de som só através de um programa adicional | [soundmodem](page:soundmodem) integrado, com FX.25 e IL2P |
| definições no registo do Windows | ficheiros TOML, ver [Pastas e ficheiros](page:reference#files) |
| letra de mapa de bits em tamanhos fixos | letra escalável de 75 a 300 %, letra de mapa de bits ainda disponível |
| Windows-1252 | também UTF-8, ajustável por ligação |

São também novidade a [lista das estações ouvidas](page:heard-follow), a leitura das ligações de terceiros,
a [baliza e o APRS](page:beacon-aprs), o [inspetor da ligação](page:ax25#inspector), a redução de imagens ao
[enviar](page:send-files) e o YAPP.

::: tip
Obtém a letra de mapa de bits do Paxon 3 desmarcando **Letra moderna** em **Ferramentas › Definições › Ecrã**.
:::
