# Porte para Windows

## Autoria e escopo

O EJM é o programa original de Mateus Iuri Rocha para a Empresa Júnior da
Fatec de Capão Bonito.

Esta branch é um porte para Windows mantido por Lynnq-tan. O trabalho desta
branch é só portar, compilar, empacotar e testar o EJM no Windows. Ela não
redefine o produto, não muda regras de negócio e não substitui o repositório
original em `levementesalgado/EJM`.

As mudanças esperadas aqui são de plataforma e distribuição:

- workflow de CI/CD para gerar instalador `.exe`;
- launcher Windows equivalente ao launcher do AppImage;
- ajustes mínimos de caminho e processo para Windows;
- documentação do porte e do empacotamento.

Qualquer mudança funcional do EJM continua pertencendo ao projeto original e
deve ser decidida com o autor.

## Arquitetura no Windows

O instalador coloca o programa em `%LOCALAPPDATA%\Programs\EJM` e guarda os
dados em `%LOCALAPPDATA%\EJM`. Atualizar o programa não apaga o banco.

O pacote contém:

- frontend Qt 5 em `ejm-frontend.exe`, com DLLs e plugins coletados pelo
  `windeployqt`;
- backend Rails em Ruby, com gems instaladas em `backend/vendor/bundle`;
- runtime Ruby privado em `ruby/`;
- serviço Rust em `ejm-rust-service.exe`;
- launcher `EJM.ps1`.

Na abertura, o launcher:

1. copia o backend para a pasta de dados quando a versão muda;
2. gera segredos locais persistentes para Rails e JWT;
3. aponta o SQLite para `%LOCALAPPDATA%\EJM\ejm.sqlite3`;
4. roda migrações e, num banco novo, o seed;
5. sobe o Puma só em `127.0.0.1`;
6. espera o endpoint `/up`;
7. abre o frontend Qt apontando para a API local;
8. encerra o backend quando o frontend fecha.

## CI/CD

O workflow `.github/workflows/windows.yml` roda em push na branch
`windows/port`, em pull request, manualmente e em tags `windows-v*`.

Ele compila frontend, backend e serviço Rust num runner Windows, monta
`dist/app`, roda um smoke test do launcher com banco temporário, gera o
instalador com Inno Setup e publica o instalador como artefato. Em tag
`windows-v*`, também publica uma GitHub Release com o instalador.

## Limites conhecidos

- O instalador ainda não é assinado, então o SmartScreen pode mostrar aviso.
- O smoke test do CI prova backend, login e gráficos com banco temporário.
  A abertura visual completa ainda deve ser conferida numa máquina Windows.
- Qt Charts e demais componentes Qt seguem as licenças dos módulos usados.
  Antes de distribuição comercial, conferir as obrigações aplicáveis.

- A tela Qt de Inteligência foi omitida nesta branch porque
  `inteligenciawidget.cpp` e `inteligenciawidget.h` ainda não existem no
  projeto original. O módulo Rust de ML também ainda não existe, então o
  modo `--inteligencia` responde indisponível nesta branch. O restante do
  backend e do serviço Rust continua no pacote para o autor adicionar a
  tela e o ML depois.

- O CI também captura telas do login e dos módulos com dados de seed e
  publica as imagens como artefato `EJM-windows-screenshots`.
