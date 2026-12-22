use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use tonic::{transport::Server, Request, Response, Status};
use tracing::{info, warn};

pub mod ejm {
    tonic::include_proto!("ejm");
}

use ejm::grafico_service_server::{GraficoService, GraficoServiceServer};
use ejm::prospeccao_service_server::{ProspeccaoService, ProspeccaoServiceServer};
use ejm::*;

mod ml;

/// Áreas de atuação da EJ e palavras-chave associadas.
const AREAS: &[(&str, &[&str])] = &[
    (
        "silvicultura",
        &[
            "floresta",
            "florestal",
            "silvicultura",
            "reflorestamento",
            "eucalipto",
            "pinus",
            "nascente",
            "manejo",
            "fsc",
            "madeira",
            "serraria",
            "mata",
        ],
    ),
    (
        "sistemas_inteligentes",
        &[
            "sistema",
            "software",
            "iot",
            "sensor",
            "automação",
            "automacao",
            "aplicativo",
            "dados",
            "dashboard",
            "api",
            "monitoramento",
            "irrigação",
            "irrigacao",
        ],
    ),
    (
        "agroindustria",
        &[
            "agroindústria",
            "agroindustria",
            "processamento",
            "alimento",
            "leite",
            "cana",
            "solo",
            "adubação",
            "adubacao",
            "qualidade",
            "cadeia",
            "frio",
        ],
    ),
    (
        "mecanizacao",
        &[
            "máquina",
            "maquina",
            "mecanização",
            "mecanizacao",
            "trator",
            "implemento",
            "logística",
            "logistica",
            "manutenção",
            "manutencao",
            "oficina",
            "colheita",
        ],
    ),
];

/// Palavras comuns que não ajudam a classificar o documento.
const STOPWORDS: &[&str] = &[
    "a", "o", "as", "os", "de", "da", "do", "das", "dos", "e", "em", "na", "no", "nas", "nos",
    "para", "por", "com", "sem", "um", "uma", "que", "se", "ao", "aos", "à", "às", "the", "of",
    "and", "to", "in",
];

const NOTICIAS_MAX: usize = 10;
const TIMEOUT_NOTICIAS: Duration = Duration::from_secs(10);

// ---------------------------------------------------------------------------
// Classificação por palavras-chave (prospecção)
// ---------------------------------------------------------------------------

/// Normaliza um texto: minúsculas e apenas letras/números/espaços.
pub(crate) fn normalizar(texto: &str) -> String {
    texto
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c.is_whitespace() {
                c
            } else {
                ' '
            }
        })
        .collect()
}

pub(crate) fn tokens(texto: &str) -> Vec<String> {
    normalizar(texto)
        .split_whitespace()
        .filter(|t| t.len() > 2 && !STOPWORDS.contains(t))
        .map(str::to_string)
        .collect()
}

struct AreaTermos {
    area: &'static str,
    /// Termos já normalizados e cercados por espaço (" termo "), prontos para
    /// a comparação por palavra/frase inteira.
    termos: Vec<String>,
}

/// Normaliza as palavras-chave uma única vez por processo.
fn tabela_termos() -> &'static [AreaTermos] {
    static TABELA: OnceLock<Vec<AreaTermos>> = OnceLock::new();

    TABELA.get_or_init(|| {
        AREAS
            .iter()
            .map(|(area, termos)| AreaTermos {
                area,
                termos: termos
                    .iter()
                    .map(|termo| normalizar(termo).trim().to_string())
                    .filter(|termo| !termo.is_empty())
                    .map(|termo| format!(" {termo} "))
                    .collect(),
            })
            .collect()
    })
}

/// Conta as áreas citadas no texto, com peso pela quantidade de termos.
/// A comparação é feita por palavra/frase inteira (não por substring), para
/// evitar que "mata" case dentro de "tomate" ou "floresta" dentro de
/// "reflorestamento".
pub(crate) fn pontuar_areas(texto: &str) -> HashMap<&'static str, f64> {
    let normalizado: String = normalizar(texto)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let alvo = format!(" {normalizado} ");
    let mut scores: HashMap<&'static str, f64> = HashMap::new();

    for area in tabela_termos() {
        let ocorrencias: usize = area
            .termos
            .iter()
            .map(|termo| alvo.matches(termo.as_str()).count())
            .sum();

        if ocorrencias > 0 {
            scores.insert(area.area, ocorrencias as f64);
        }
    }

    scores
}

/// Extrai os termos mais frequentes do texto (excluindo stopwords).
fn palavras_frequentes(texto: &str, limite: usize) -> Vec<String> {
    let mut contagem: HashMap<String, usize> = HashMap::new();
    for token in tokens(texto) {
        *contagem.entry(token).or_insert(0) += 1;
    }

    let mut pares: Vec<(String, usize)> = contagem.into_iter().collect();
    pares.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    pares
        .into_iter()
        .take(limite)
        .map(|(palavra, _)| palavra)
        .collect()
}

/// Heurística de confiança: quanto mais texto e mais áreas identificadas,
/// maior a confiança. Não é um modelo de ML — é apenas um indicador de
/// cobertura da análise por palavras-chave.
fn confianca(num_palavras: usize, num_areas: usize) -> f64 {
    let cobertura = (num_palavras as f64 / 200.0).min(1.0);
    let diversidade = (num_areas as f64 / AREAS.len() as f64).min(1.0);
    ((cobertura * 0.5) + (diversidade * 0.5)).clamp(0.0, 1.0)
}

#[derive(Default)]
pub struct ProspeccaoServiceImpl;

#[tonic::async_trait]
impl ProspeccaoService for ProspeccaoServiceImpl {
    async fn analisar_documentos(
        &self,
        request: Request<AnalisarRequest>,
    ) -> Result<Response<AnalisarResponse>, Status> {
        let req = request.into_inner();

        if req.documentos.is_empty() {
            return Err(Status::invalid_argument(
                "nenhum documento enviado para análise",
            ));
        }

        let texto = req.documentos.join(" ");
        let num_palavras = tokens(&texto).len();
        let scores = pontuar_areas(&texto);

        let mut areas: Vec<(&str, f64)> = scores.into_iter().collect();
        areas.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        let tags: Vec<String> = areas
            .iter()
            .take(5)
            .map(|(area, _)| area.to_string())
            .collect();

        let resumo = format!(
            "{} documento(s), {} palavra(s) analisada(s); áreas detectadas: {}",
            req.documentos.len(),
            num_palavras,
            if tags.is_empty() {
                "nenhuma".to_string()
            } else {
                tags.join(", ")
            }
        );

        info!(cliente_id = %req.cliente_id, documentos = req.documentos.len(), "análise concluída");

        Ok(Response::new(AnalisarResponse {
            confianca: confianca(num_palavras, tags.len()),
            tags,
            resumo,
        }))
    }

    /// Rastreia notícias reais via feed RSS do Google Notícias.
    ///
    /// Não há modelo/coletor proprietário: a fonte é pública e o resultado é
    /// o que estiver disponível no momento da consulta. Falhas de rede viram
    /// `Status::unavailable` em vez de notícias fictícias.
    async fn rastrear_empresa(
        &self,
        request: Request<RastrearRequest>,
    ) -> Result<Response<RastrearResponse>, Status> {
        let req = request.into_inner();
        let empresa = req.empresa_nome.trim().to_string();

        if empresa.is_empty() {
            return Err(Status::invalid_argument("empresa_nome é obrigatório"));
        }

        let (noticias, periodo) = buscar_noticias(&empresa)
            .map_err(|e| Status::unavailable(format!("falha ao buscar notícias: {e}")))?;

        info!(empresa = %empresa, noticias = noticias.len(), "rastreamento concluído");

        Ok(Response::new(RastrearResponse {
            empresa_nome: empresa,
            noticias,
            periodo_contrato: periodo,
            status: "ok".to_string(),
        }))
    }

    async fn gerar_tags(
        &self,
        request: Request<TagsRequest>,
    ) -> Result<Response<TagsResponse>, Status> {
        let req = request.into_inner();

        if req.texto.trim().is_empty() {
            return Err(Status::invalid_argument("texto é obrigatório"));
        }

        let scores = pontuar_areas(&req.texto);
        let mut tags: Vec<String> = scores.keys().map(|area| area.to_string()).collect();
        tags.sort();

        // Se nenhuma área foi identificada, ao menos devolve os termos mais
        // frequentes para a diretoria usar como tags manuais.
        if tags.is_empty() {
            tags = palavras_frequentes(&req.texto, 5);
        }

        Ok(Response::new(TagsResponse {
            tags,
            scores: scores
                .into_iter()
                .map(|(area, peso)| (area.to_string(), peso))
                .collect(),
        }))
    }
}

// ---------------------------------------------------------------------------
// Rastreamento de notícias (RSS público)
// ---------------------------------------------------------------------------

/// Codifica um termo de busca para query string (espaços como `+`).
fn url_encode(texto: &str) -> String {
    let mut saida = String::new();
    for byte in texto.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                saida.push(byte as char)
            }
            b' ' => saida.push('+'),
            _ => saida.push_str(&format!("%{byte:02X}")),
        }
    }
    saida
}

/// Converte a data RFC 822 do RSS ("Mon, 17 Nov 2026 10:00:00 GMT") em
/// "2026-11-17". Se não reconhecer o formato, devolve o texto original.
fn formatar_data(data: &str) -> String {
    const MESES: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    let partes: Vec<&str> = data.split_whitespace().collect();
    if partes.len() < 4 {
        return data.to_string();
    }

    let dia = partes[1];
    let mes = partes[2];
    let ano = partes[3];

    match MESES.iter().position(|m| *m == mes) {
        Some(indice) if dia.chars().all(|c| c.is_ascii_digit()) => {
            format!("{ano}-{:02}-{dia:0>2}", indice + 1)
        }
        _ => data.to_string(),
    }
}

/// Extrai título, link e data dos `<item>` de um feed RSS.
fn parse_rss(xml: &str) -> Vec<(String, String, String)> {
    use quick_xml::events::Event;
    use quick_xml::Reader;

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut itens = Vec::new();
    let mut dentro_item = false;
    let mut campo = String::new();
    let mut titulo = String::new();
    let mut link = String::new();
    let mut data = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match e.name().into_inner() {
                "item" => {
                    dentro_item = true;
                    titulo.clear();
                    link.clear();
                    data.clear();
                }
                "title" if dentro_item => campo = "title".to_string(),
                "link" if dentro_item => campo = "link".to_string(),
                "pubDate" if dentro_item => campo = "pubDate".to_string(),
                _ => {}
            },
            Ok(Event::Text(e)) => {
                if dentro_item && !campo.is_empty() {
                    let texto = quick_xml::escape::unescape(&e)
                        .map(|t| t.into_owned())
                        .unwrap_or_default();
                    match campo.as_str() {
                        "title" => titulo.push_str(&texto),
                        "link" => link.push_str(&texto),
                        "pubDate" => data.push_str(&texto),
                        _ => {}
                    }
                }
            }
            Ok(Event::End(e)) => match e.name().into_inner() {
                "item" => {
                    dentro_item = false;
                    if !titulo.trim().is_empty() {
                        itens.push((
                            titulo.trim().to_string(),
                            link.trim().to_string(),
                            formatar_data(data.trim()),
                        ));
                    }
                    campo.clear();
                }
                "title" | "link" | "pubDate" => campo.clear(),
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }

    itens
}

/// Consulta o Google Notícias (RSS) e devolve as manchetes mais recentes.
///
/// Retorna `(titulos, periodo)` onde `periodo` é o intervalo de datas
/// encontrado ("2026-01-01 a 2026-02-03"), útil para preencher a prospecção.
fn buscar_noticias(empresa: &str) -> Result<(Vec<String>, String), String> {
    let consulta = url_encode(empresa);

    // Duas fontes públicas de RSS. O Google costuma limitar requisições com
    // User-Agent não-browser, por isso usamos um UA de navegador e caímos
    // para o Bing se a primeira falhar.
    let fontes = [
        format!("https://news.google.com/rss/search?q={consulta}&hl=pt-BR&gl=BR&ceid=BR:pt-419"),
        format!("https://www.bing.com/news/search?q={consulta}&format=rss"),
    ];

    let cliente = reqwest::blocking::Client::builder()
        .timeout(TIMEOUT_NOTICIAS)
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36")
        .build()
        .map_err(|e| e.to_string())?;

    let mut erros = Vec::new();
    let mut itens = Vec::new();
    let mut alguma_fonte_respondeu = false;

    for url in &fontes {
        match cliente.get(url).send() {
            Ok(resposta) if resposta.status().is_success() => match resposta.text() {
                Ok(xml) => {
                    alguma_fonte_respondeu = true;
                    let encontrados = parse_rss(&xml);
                    if !encontrados.is_empty() {
                        itens = encontrados;
                        break;
                    }
                }
                Err(e) => erros.push(format!("{url}: {e}")),
            },
            Ok(resposta) => erros.push(format!("{url}: HTTP {}", resposta.status())),
            Err(e) => erros.push(format!("{url}: {e}")),
        }
    }

    // Fonte respondeu mas não há notícias sobre a empresa: não é erro.
    if itens.is_empty() && !alguma_fonte_respondeu {
        return Err(erros.join("; "));
    }

    let mut datas: Vec<String> = itens
        .iter()
        .map(|(_, _, data)| data.clone())
        .filter(|data| data.len() == 10 && data.as_bytes()[4] == b'-')
        .collect();
    datas.sort();

    let periodo = match (datas.first(), datas.last()) {
        (Some(inicio), Some(fim)) if inicio != fim => format!("{inicio} a {fim}"),
        (Some(dia), _) => dia.clone(),
        _ => String::new(),
    };

    let noticias = itens
        .into_iter()
        .take(NOTICIAS_MAX)
        .map(|(titulo, _, data)| {
            if data.is_empty() {
                titulo
            } else {
                format!("{titulo} ({data})")
            }
        })
        .collect();

    Ok((noticias, periodo))
}

// ---------------------------------------------------------------------------
// Gráficos: agregações lidas diretamente do SQLite do Rails
// ---------------------------------------------------------------------------

/// Abre o banco do Rails em modo somente leitura.
fn abrir_banco() -> Result<Connection, Box<dyn std::error::Error>> {
    let caminho = std::env::var("EJM_DB_PATH").unwrap_or_else(|_| {
        let raiz = std::env::var("EJM_RAIZ").unwrap_or_else(|_| ".".to_string());
        format!("{raiz}/backend/db/development.sqlite3")
    });

    let conexao = Connection::open_with_flags(&caminho, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    Ok(conexao)
}

fn dados_financeiros(
    conexao: &Connection,
    req: &DadosFinanceirosRequest,
) -> Result<DadosFinanceirosResponse, rusqlite::Error> {
    let projeto_id = req.projeto_id;
    let inicio = req.periodo_inicio.trim();
    let fim = req.periodo_fim.trim();

    let filtro = "(:projeto_id = 0 OR projeto_id = :projeto_id)
                  AND (:inicio = '' OR data >= :inicio)
                  AND (:fim = '' OR data <= :fim)";

    let total_entradas: f64 = conexao.query_row(
        &format!(
            "SELECT COALESCE(SUM(valor), 0) FROM financeiros WHERE tipo = 'entrada' AND {filtro}"
        ),
        rusqlite::named_params! {
            ":projeto_id": projeto_id,
            ":inicio": inicio,
            ":fim": fim,
        },
        |linha| linha.get(0),
    )?;

    let total_saidas: f64 = conexao.query_row(
        &format!(
            "SELECT COALESCE(SUM(valor), 0) FROM financeiros
             WHERE tipo IN ('saida', 'despesa', 'infraestrutura', 'evento') AND {filtro}"
        ),
        rusqlite::named_params! {
            ":projeto_id": projeto_id,
            ":inicio": inicio,
            ":fim": fim,
        },
        |linha| linha.get(0),
    )?;

    let mut comando = conexao.prepare(&format!(
        "SELECT descricao, valor, data FROM financeiros WHERE {filtro} ORDER BY data DESC LIMIT 500"
    ))?;

    let itens = comando
        .query_map(
            rusqlite::named_params! {
                ":projeto_id": projeto_id,
                ":inicio": inicio,
                ":fim": fim,
            },
            |linha| {
                Ok(ItemFinanceiro {
                    descricao: linha.get(0)?,
                    valor: linha.get(1)?,
                    data: linha.get(2)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(DadosFinanceirosResponse {
        total_entradas,
        total_saidas,
        lucro: total_entradas - total_saidas,
        itens,
    })
}

fn dados_projetos(
    conexao: &Connection,
    req: &DadosProjetosRequest,
) -> Result<DadosProjetosResponse, rusqlite::Error> {
    let status = req.status.trim();
    let ano = req.ano;

    let filtro = "(:status = '' OR status = :status)
                  AND (:ano = 0 OR CAST(strftime('%Y', data_criacao) AS INTEGER) = :ano)";

    let (total_projetos, projetos_ativos, projetos_concluidos): (i32, i32, i32) =
        conexao.query_row(
            &format!(
                "SELECT COUNT(*),
                        COALESCE(SUM(CASE WHEN status IN ('aprovado', 'em_andamento') THEN 1 ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN status = 'concluido' THEN 1 ELSE 0 END), 0)
                 FROM projetos WHERE {filtro}"
            ),
            rusqlite::named_params! { ":status": status, ":ano": ano },
            |linha| Ok((linha.get(0)?, linha.get(1)?, linha.get(2)?)),
        )?;

    let mut comando = conexao.prepare(&format!(
        "SELECT id, titulo, status, COALESCE(valor, 0) FROM projetos
         WHERE {filtro} ORDER BY data_criacao DESC LIMIT 200"
    ))?;

    let projetos = comando
        .query_map(
            rusqlite::named_params! { ":status": status, ":ano": ano },
            |linha| {
                Ok(ProjetoResumo {
                    id: linha.get(0)?,
                    titulo: linha.get(1)?,
                    status: linha.get(2)?,
                    valor: linha.get(3)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(DadosProjetosResponse {
        total_projetos,
        projetos_ativos,
        projetos_concluidos,
        projetos,
    })
}

#[derive(Default)]
pub struct GraficoServiceImpl;

#[tonic::async_trait]
impl GraficoService for GraficoServiceImpl {
    async fn gerar_dados_financeiros(
        &self,
        request: Request<DadosFinanceirosRequest>,
    ) -> Result<Response<DadosFinanceirosResponse>, Status> {
        let conexao = abrir_banco()
            .map_err(|e| Status::failed_precondition(format!("banco indisponível: {e}")))?;
        let dados = dados_financeiros(&conexao, &request.into_inner())
            .map_err(|e| Status::internal(format!("falha na agregação: {e}")))?;

        Ok(Response::new(dados))
    }

    async fn gerar_dados_projetos(
        &self,
        request: Request<DadosProjetosRequest>,
    ) -> Result<Response<DadosProjetosResponse>, Status> {
        let conexao = abrir_banco()
            .map_err(|e| Status::failed_precondition(format!("banco indisponível: {e}")))?;
        let dados = dados_projetos(&conexao, &request.into_inner())
            .map_err(|e| Status::internal(format!("falha na agregação: {e}")))?;

        Ok(Response::new(dados))
    }
}

// ---------------------------------------------------------------------------
// Entrada: servidor gRPC ou modo CLI (usado pelo Rails)
// ---------------------------------------------------------------------------

/// `ejm-rust-service --rastrear "Empresa LTDA"` imprime JSON no stdout.
/// `ejm-rust-service --inteligencia` roda o motor de ML/matching no SQLite.
/// São as pontes usadas pelo Rails, sem precisar compilar a gem `grpc`.
fn executar_cli(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--inteligencia") {
        match abrir_banco().and_then(|conexao| ml::gerar_inteligencia(&conexao)) {
            Ok(dados) => println!("{dados}"),
            Err(erro) => {
                eprintln!("{erro}");
                std::process::exit(3);
            }
        }
        return true;
    }

    let Some(posicao) = args.iter().position(|a| a == "--rastrear") else {
        return false;
    };

    let Some(empresa) = args.get(posicao + 1).map(|a| a.trim()) else {
        eprintln!("uso: ejm-rust-service --rastrear \"Nome da Empresa\"");
        std::process::exit(2);
    };

    if empresa.is_empty() {
        eprintln!("nome da empresa não informado");
        std::process::exit(2);
    }

    match buscar_noticias(empresa) {
        Ok((noticias, periodo)) => {
            let resposta = serde_json::json!({
                "empresa_nome": empresa,
                "noticias": noticias,
                "periodo_contrato": periodo,
                "status": "ok"
            });
            println!("{resposta}");
        }
        Err(erro) => {
            eprintln!("{erro}");
            std::process::exit(3);
        }
    }

    true
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "ejm_rust_service=info".into()),
        )
        .init();

    // O modo CLI usa um cliente HTTP bloqueante, que cria o próprio runtime;
    // por isso ele roda antes de subir o runtime do Tokio.
    let args: Vec<String> = std::env::args().collect();
    if executar_cli(&args) {
        return Ok(());
    }

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(servidor())
}

async fn servidor() -> Result<(), Box<dyn std::error::Error>> {
    let addr = std::env::var("EJM_GRPC_ADDR")
        .unwrap_or_else(|_| "[::1]:50051".to_string())
        .parse()?;

    info!(%addr, "serviço gRPC do EJM iniciado");

    let prospeccao = ProspeccaoServiceImpl::default();
    let grafico = GraficoServiceImpl::default();

    Server::builder()
        .add_service(ProspeccaoServiceServer::new(prospeccao))
        .add_service(GraficoServiceServer::new(grafico))
        .serve_with_shutdown(addr, async {
            let _ = tokio::signal::ctrl_c().await;
            info!("encerrando");
        })
        .await?;

    warn!("servidor encerrado");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn banco_teste() -> Connection {
        let conexao = Connection::open_in_memory().unwrap();
        conexao
            .execute_batch(
                "CREATE TABLE financeiros (
                    id INTEGER PRIMARY KEY,
                    projeto_id INTEGER,
                    tipo TEXT,
                    valor REAL,
                    data TEXT,
                    descricao TEXT
                 );
                 CREATE TABLE projetos (
                    id INTEGER PRIMARY KEY,
                    titulo TEXT,
                    status TEXT,
                    valor REAL,
                    data_criacao TEXT
                 );
                 INSERT INTO financeiros VALUES
                    (1, 1, 'entrada', 1000.0, '2026-01-10', 'Parcela 1'),
                    (2, 1, 'despesa', 250.0, '2026-01-15', 'Material'),
                    (3, 2, 'entrada', 500.0, '2026-02-01', 'Parcela 2'),
                    (4, NULL, 'infraestrutura', 100.0, '2026-02-10', 'Internet');
                 INSERT INTO projetos VALUES
                    (1, 'Projeto A', 'em_andamento', 3000.0, '2026-01-05'),
                    (2, 'Projeto B', 'concluido', 2000.0, '2025-12-01'),
                    (3, 'Projeto C', 'pendente', 800.0, '2026-02-20');",
            )
            .unwrap();
        conexao
    }

    #[test]
    fn normaliza_acentos_e_pontuacao() {
        assert_eq!(normalizar("Irrigação, AUTOMAÇÃO!"), "irrigação  automação ");
    }

    #[test]
    fn identifica_area_por_palavra_chave() {
        let scores = pontuar_areas("Projeto de reflorestamento e manejo florestal com eucalipto");
        assert_eq!(scores.get("silvicultura").copied(), Some(4.0));
        assert!(!scores.contains_key("mecanizacao"));
    }

    #[test]
    fn identifica_multiplas_areas() {
        let scores = pontuar_areas("Automação da linha de processamento de leite com sensores");
        assert!(scores.contains_key("sistemas_inteligentes"));
        assert!(scores.contains_key("agroindustria"));
    }

    #[test]
    fn ignora_stopwords_na_frequencia() {
        let palavras = palavras_frequentes("o projeto de projeto para projeto", 3);
        assert_eq!(palavras.first().map(String::as_str), Some("projeto"));
        assert!(!palavras.iter().any(|p| p == "para"));
    }

    #[test]
    fn confianca_cresce_com_cobertura() {
        assert!(confianca(500, 4) > confianca(10, 1));
        assert!((0.0..=1.0).contains(&confianca(1000, 10)));
    }

    #[test]
    fn tags_vazias_caem_para_palavras_frequentes() {
        let tags = palavras_frequentes("contrato contrato contrato reunião", 5);
        assert_eq!(tags.first().map(String::as_str), Some("contrato"));
    }

    #[test]
    fn codifica_termo_de_busca() {
        assert_eq!(
            url_encode("Serralheria São João"),
            "Serralheria+S%C3%A3o+Jo%C3%A3o"
        );
    }

    #[test]
    fn converte_data_rfc822() {
        assert_eq!(formatar_data("Mon, 17 Nov 2026 10:00:00 GMT"), "2026-11-17");
        assert_eq!(formatar_data("data qualquer"), "data qualquer");
    }

    #[test]
    fn extrai_itens_do_rss() {
        let xml = r#"<?xml version="1.0"?><rss><channel>
            <item><title>Empresa amplia fábrica</title><link>https://exemplo/1</link><pubDate>Mon, 17 Nov 2026 10:00:00 GMT</pubDate></item>
            <item><title>Nova certificação</title><link>https://exemplo/2</link><pubDate>Tue, 18 Nov 2026 08:30:00 GMT</pubDate></item>
        </channel></rss>"#;

        let itens = parse_rss(xml);
        assert_eq!(itens.len(), 2);
        assert_eq!(itens[0].0, "Empresa amplia fábrica");
        assert_eq!(itens[0].2, "2026-11-17");
        assert_eq!(itens[1].1, "https://exemplo/2");
    }

    #[test]
    fn ignora_item_sem_titulo() {
        let xml = r#"<rss><channel><item><link>x</link></item><item><title>Ok</title></item></channel></rss>"#;
        assert_eq!(parse_rss(xml).len(), 1);
    }

    #[test]
    fn agrega_financeiro_global() {
        let conexao = banco_teste();
        let req = DadosFinanceirosRequest {
            projeto_id: 0,
            periodo_inicio: String::new(),
            periodo_fim: String::new(),
        };

        let dados = dados_financeiros(&conexao, &req).unwrap();
        assert_eq!(dados.total_entradas, 1500.0);
        assert_eq!(dados.total_saidas, 350.0);
        assert_eq!(dados.lucro, 1150.0);
        assert_eq!(dados.itens.len(), 4);
    }

    #[test]
    fn agrega_financeiro_por_projeto_e_periodo() {
        let conexao = banco_teste();
        let req = DadosFinanceirosRequest {
            projeto_id: 1,
            periodo_inicio: "2026-01-01".to_string(),
            periodo_fim: "2026-01-31".to_string(),
        };

        let dados = dados_financeiros(&conexao, &req).unwrap();
        assert_eq!(dados.total_entradas, 1000.0);
        assert_eq!(dados.total_saidas, 250.0);
        assert_eq!(dados.itens.len(), 2);
    }

    #[test]
    fn agrega_projetos_por_status_e_ano() {
        let conexao = banco_teste();

        let todos = dados_projetos(
            &conexao,
            &DadosProjetosRequest {
                status: String::new(),
                ano: 0,
            },
        )
        .unwrap();
        assert_eq!(todos.total_projetos, 3);
        assert_eq!(todos.projetos_ativos, 1);
        assert_eq!(todos.projetos_concluidos, 1);

        let em_andamento = dados_projetos(
            &conexao,
            &DadosProjetosRequest {
                status: "em_andamento".to_string(),
                ano: 2026,
            },
        )
        .unwrap();
        assert_eq!(em_andamento.total_projetos, 1);
        assert_eq!(em_andamento.projetos[0].titulo, "Projeto A");

        let sem_resultado = dados_projetos(
            &conexao,
            &DadosProjetosRequest {
                status: String::new(),
                ano: 2024,
            },
        )
        .unwrap();
        assert_eq!(sem_resultado.total_projetos, 0);
    }
}
