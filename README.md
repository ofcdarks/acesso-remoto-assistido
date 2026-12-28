# Acesso remoto assistido

Programa de acesso remoto para suporte, em que **ninguém entra sem a pessoa clicar em "Aceitar"**. É uma versão modificada do [RustDesk](https://github.com/rustdesk/rustdesk) 1.5.5, feita em dezembro de 2026. Não é o RustDesk oficial e não tem ligação com a equipe dele.

Só para Windows 64 bits. O texto original do projeto está em [docs/README-RUSTDESK.md](docs/README-RUSTDESK.md).

## O que esta versão faz

São dois programas: o do **cliente** só recebe, o do **atendente** só entra.

O do cliente vive um atendimento e fecha:

1. só abre a partir de outro programa, com número e senha novos;
2. a senha certa serve uma vez e apenas mostra a pergunta na tela;
3. ninguém vê nem mexe em nada antes do clique em "Aceitar";
4. durante o acesso, um aviso com o botão "Encerrar agora" fica sempre à vista;
5. terminou, caiu a conexão, passou o prazo ou o programa que o abriu fechou: ele fecha junto.

Não instala serviço, não abre com o Windows, não tem senha fixa e não funciona com poder de administrador. Ficam desligados: acesso às pastas, conversa, câmera, som, terminal, gravação, reinício, tela preta e bloqueio do teclado do cliente. Quem atende pode colar textos e arquivos no computador do cliente; o que o cliente copia não sai do computador dele. Os dois programas só falam com o servidor escolhido na montagem.

## Onde estão as mudanças

As regras ficam em [`src/atendimento.rs`](src/atendimento.rs) e as telas em [`flutter/lib/desktop/pages/atendimento_page.dart`](flutter/lib/desktop/pages/atendimento_page.dart). O resto são ligações pequenas; procure por `atendimento` no código ou compare com a etiqueta `1.5.5` do projeto original.

## Como outro programa abre o do cliente

Abra `acesso-remoto.exe --atendimento` com entrada e saída ligadas e leia uma linha JSON por evento, ignorando qualquer outra linha:

```
{"evento":"pronto","numero":"1234567890","senha":"abcd2345"}
{"evento":"aceito"}
{"evento":"fim","motivo":"encerrado"}
```

Motivos: `encerrado`, `recusado`, `prazo`, `sem-resposta`, `senha-errada`, `limite`, `sem-servidor`, `administrador`, `programa-fechou`. Fechar a entrada encerra o atendimento. O fim do processo também vale como fim do atendimento, mesmo sem a última linha.

O atendente abre `acesso-remoto-atendente.exe --connect NÚMERO --password SENHA`.

## Como montar

Use a ação [Montar](.github/workflows/montar.yml), com um [rustdesk-server](https://github.com/rustdesk/rustdesk-server) próprio. As duas configurações necessárias estão explicadas no começo do arquivo.

Para usar outro nome nas janelas, crie `data/nome.txt` ao lado do programa montado. Cliente e atendente precisam de nomes diferentes.

## Licença

[GNU AGPL-3.0](LICENCE), a mesma do original. Copyright © Purslane Tech Pte. Ltd. e colaboradores do RustDesk. As modificações, de dezembro de 2026, estão sob a mesma licença. Sem garantia.

Acessar um computador sem autorização de quem o usa é proibido.
