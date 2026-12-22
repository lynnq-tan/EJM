# EJM — Backend (Rails 7.2 API only)

API REST consumida pelo frontend Qt. Banco SQLite, autenticação JWT e RBAC por
cargo da diretoria.

## Requisitos

- Ruby 3.4.x (ver `.ruby-version`) — 3.2+ funciona
- Bundler (`gem install bundler`)
- SQLite 3 (a gem `sqlite3` traz o binário; o sistema precisa apenas do
  `libsqlite3`)

## Setup

```bash
cd backend
bundle install
bin/rails db:prepare   # cria, migra e carrega o schema
bin/rails db:seed      # dados de exemplo (idempotente)
bin/rails server -p 3000
```

O frontend espera a API em `http://localhost:3000/api/v1` (configurável pela
variável `EJM_API_URL`).

## Teste rápido

```bash
TOKEN=$(curl -s -X POST http://localhost:3000/api/v1/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"ra":"2024001","senha":"123456"}' | ruby -rjson -e 'puts JSON.parse(STDIN.read)["token"]')

curl -s http://localhost:3000/api/v1/projetos?search=serra -H "Authorization: Bearer $TOKEN"
```

Credenciais de teste: RA `2024001`–`2024005`, senha `123456`.

## Estrutura

- `app/controllers/api/v1/` — endpoints por entidade
- `app/models/` — regras de negócio e validações em PT-BR
- `app/models/concerns/busca_textual.rb` — busca case-insensitive portátil
  (SQLite/PostgreSQL)
- `app/lib/json_web_token.rb` — encode/decode JWT (HS256)
- `app/services/rastrear_noticias.rb` — ponte com o binário Rust
  (`ejm-rust-service --rastrear NOME`)
- `app/services/inteligencia_clientes.rb` — ponte com o motor de ML do Rust
  (`ejm-rust-service --inteligencia`, lendo o SQLite via `EJM_DB_PATH`)
- `app/controllers/application_controller.rb` — autenticação + filtros de RBAC

## Endpoints principais

- `POST /api/v1/auth/login` (RA + senha) → `{ token, diretor }`
- `GET /api/v1/dashboard`
- `GET /api/v1/graficos` (séries agregadas para os gráficos)
- `GET /api/v1/inteligencia` (ML/DL: propensão de prospecções, potencial de
  clientes, prestações por área/curso e alunos recomendados)
- `GET /api/v1/auth/me` e `PUT /api/v1/auth/perfil` (conta logada)
- CRUD de `projetos`, `clientes`, `colaboradores`, `diretorias`, `area_atuacoes`
- `GET /api/v1/contratos` e `GET /api/v1/projetos/:id/contratos`
- `GET /api/v1/financeiros` e `GET /api/v1/projetos/:id/financeiros`
- `POST /api/v1/prospeccoes/:id/{analisar,rastrear,converter,perder}`

## Variáveis de ambiente

- `EJM_JWT_SECRET` — segredo do JWT (padrão: `secret_key_base`)
- `EJM_RUST_BIN` — caminho do binário Rust (padrão: `../ejm-rust-service` ou `../rust-service/target/{release,debug}`)
- `EJM_DB_PATH` / `EJM_RAIZ` — banco e raiz usados pelo serviço Rust
- `EJM_FORCE_SSL=true` — força HTTPS (deploy atrás de proxy TLS)

## Autorização (RBAC)

| Cargo | admin | projetos | financeiro | pessoas |
|---|---|---|---|---|
| Presidente / Vice-Presidente | ✅ | ✅ | ✅ | ✅ |
| Diretor-Comercial / Diretor-Tecnico | — | ✅ | — | — |
| Diretor-Financeiro | — | — | ✅ | — |
| Diretor-Academico | — | — | — | ✅ |
| Diretor-Administrativo | — | — | ✅ | ✅ |

Ações negadas retornam `403` com `{"error": "..."}`. O frontend desabilita os
botões correspondentes e exibe a mensagem.

## Segurança

- `senha_hash` com bcrypt manual (sem `has_secure_password`)
- JWT HS256 válido por 24h; segredo em `EJM_JWT_SECRET` ou
  `Rails.application.secret_key_base`
- `config/master.key` **não é versionado**. Em um clone novo, rode
  `bin/rails credentials:edit` (gera a chave) ou defina `RAILS_MASTER_KEY`.
- App roda local/offline; não há CORS nem exposição pública por padrão.

## Verificações

```bash
bin/brakeman --no-pager
bin/rubocop
```
