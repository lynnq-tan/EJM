# EJM — Sistema de Gestão para Empresa Júnior

Sistema desktop para gestão da Empresa Júnior da Fatec de Capão Bonito - SP.

## Stack

| Componente | Tecnologia | Versão |
|-----------|-----------|--------|
| Backend | Ruby on Rails API Only | 7.2 |
| Linguagem | Ruby | 3.4 |
| Tarefas pesadas | Rust (gRPC: tags/prospecção) | 2021 edition |
| Frontend | Qt C++ desktop | 5.15 |
| Gráficos | Qt Charts | 5.15 |
| Banco | SQLite | portável |
| Comunicação | REST (Qt ↔ Rails) e gRPC (Rails ↔ Rust, em integração) | — |
| Auth | JWT + bcrypt manual | — |
| Deploy | Executável único (`EJM-x86_64.run`) / AppImage | frontend + backend + Qt 5 + Ruby |
| Visual | Fusion com tema claro moderno (QSS) | — |

> **Porte para Windows:** a branch `windows/port` é um porte mantido por
> Lynnq-tan a partir deste EJM original de Mateus Iuri Rocha. Ela só compila,
> empacota e testa o programa no Windows. Veja `docs/10-windows-port.md`.

## Funcionalidades

- Gestão de projetos multidisciplinares (aprovar/reprovar/iniciar/concluir)
- Controle de diretoria com RBAC (7 cargos)
- Cadastro de colaboradores e prestadores de serviço
- Gestão de clientes e contratos (tela própria)
- Controle financeiro (entradas, saídas, saldo) por projeto e global, com tela própria
- Gestão da diretoria e permissões por cargo
- Tela **Meu Perfil** por conta logada (dados, senha e permissões do cargo)
- Painel de decisão com 8 KPIs, leitura executiva automática e 16 gráficos
  Qt Charts (financeiro mensal/acumulado, categorias, projetos por status,
  área, prazo, cliente e mês, horas por colaborador, cursos, prospecções e
  contratos)
- Prospecção de clientes com tags por palavras-chave e rastreamento de notícias (serviço Rust)
- Tela **Inteligência** com deep learning (rede neural MLP 8-8-1) para
  propensão de conversão e potencial dos clientes, e cruzamento de perfis
  com os alunos disponíveis (áreas, skills, horas livres e histórico)
- Login com aviso inline de credenciais inválidas
- Filtros por status e busca textual (cliente e servidor)

## Estrutura

```
EJM/
├── backend/           # Rails 7.2 API Only (SQLite)
├── rust-service/      # Rust (gRPC: prospecção e agregações)
├── frontend/          # Qt 5 C++ Desktop (Qt Charts)
├── AppDir/            # Estrutura AppImage gerada (binário e backend: gitignored)
├── scripts/           # build-appimage.sh
├── docs/              # Documentação UML + ambiente de dev
└── NOTAS.md           # Decisões técnicas detalhadas
```

## Setup

Ambiente sem root (Gentoo, Ruby compilado e Qt via aqtinstall): veja
`docs/07-ambiente-dev.md`.

```bash
# Backend
cd backend && bundle install
bin/rails db:prepare db:seed
bin/rails server -p 3000

# Frontend (em outro terminal)
cd frontend && cmake -S . -B build -DCMAKE_PREFIX_PATH=/caminho/para/Qt5/5.15.2/gcc_64
cmake --build build -j"$(nproc)"
./build/ejm-frontend

# AppImage
APPIMAGE=1 ./scripts/build-appimage.sh
./EJM-x86_64.AppImage
```

## Credenciais de Teste

| Usuário | RA | Senha |
|---------|-----|-------|
| Presidente | 2024001 | 123456 |
| Vice-Presidente | 2024002 | 123456 |
| Diretor Financeiro | 2024003 | 123456 |
| Diretor Técnico | 2024004 | 123456 |
| Diretor Comercial | 2024005 | 123456 |

## Documentação

- `docs/01-ER-diagram.md` … `docs/06-estrutura-diretorios.md` — UML em PlantUML e arquitetura
  (renderize com `./scripts/render-docs.sh`)
- `docs/07-ambiente-dev.md` — como instalar as dependências sem root e empacotar
- `docs/08-api-reference.md` — endpoints, permissões e formatos JSON
- `docs/09-regras-de-negocio.md` — validações, enums e regras
- `backend/README.md` — API, RBAC e segurança
- `NOTAS.md` — decisões técnicas e contexto do projeto
