O indicativo de origem de uma trama AX.25 não é autenticado. Uma assinatura PGP comprova a autoria e a integridade de um texto; o próprio
texto continua legível. O Paxon não oferece cifra, uma vez que esta não é permitida no radioamadorismo.

## Configurar o GnuPG {#prepare}

O Paxon precisa do GnuPG 2:

- Linux: pacote `gnupg`, geralmente já instalado.
- macOS: `brew install gnupg`.
- Windows: [Gpg4win](https://www.gpg4win.org/). O Paxon procura o `gpg` em `Program Files\GnuPG\bin` e depois, como nos outros sistemas, no
  caminho de procura.

Gera um par de chaves no Kleopatra (Gpg4win) ou com `gpg --quick-gen-key DL1ABC`. As estações que vão verificar as suas assinaturas
precisam da chave pública.

## Assinar textos {#sign}

1. Em **Ficheiro › Enviar**, escolha o protocolo **Texto**.
2. Avance com **Seguinte** até ao último passo.
3. Ative **Assinar** e escolha a chave em **Chave privada**.
4. Clique em **Concluir**. A frase-passe é pedida pelo próprio GnuPG.

## Verificar assinaturas {#check}

O Paxon verifica os textos assinados na receção e escreve o resultado na consola:

«A assinatura é válida.»
:   Texto inalterado, a assinatura corresponde à chave.

«A assinatura não é válida, a mensagem foi alterada.»
:   O texto foi manipulado ou alterado pelo caminho, por exemplo por uma conversão do conjunto de caracteres numa BBS.

«Desconhecida» com um ID
:   Falta a chave pública do remetente.

**Mostrar resultados simplificados da verificação de assinaturas** em **Ferramentas › Definições › Avançado** encurta a saída.

## Chaves públicas {#keys}

**Adicionar automaticamente as chaves públicas ao porta-chaves**, na mesma página, inclui as chaves públicas recebidas num porta-chaves
próprio; está desativado por predefinição. O Paxon não aceita chaves secretas.

::: warning
Uma chave recebida via rádio ainda não é prova de identidade. Compare a impressão digital com o titular por outra via.
:::
