//! Motor de inteligência: inferência de perfis de clientes/prospecções e
//! cruzamento com os perfis dos alunos disponíveis.
//!
//! A propensão de conversão usa uma rede neural MLP (8 entradas, 8 neurônios
//! ocultos com tanh e 1 saída sigmoide). Quando há prospecções rotuladas
//! (convertido/perdido) de ambas as classes o modelo é treinado por
//! backpropagation sobre os dados do banco; sem rótulos suficientes ele usa
//! priors heurísticos definidos a partir das áreas/potencial do cliente.
//! O matching cliente × aluno combina similaridade de cosseno (áreas e
//! palavras-chave) com disponibilidade de horas e experiência.

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use serde_json::{json, Value};

use crate::{normalizar, pontuar_areas, tokens};

pub const AREAS_ORDEM: [&str; 4] = [
    "silvicultura",
    "sistemas_inteligentes",
    "agroindustria",
    "mecanizacao",
];

const LIMITE_HORAS: f64 = 480.0;

/// Palavras comuns a quase todos os projetos/clientes; entram na similaridade
/// textual, mas não ajudam a explicar uma recomendação de aluno.
const TERMOS_GENERICOS: [&str; 12] = [
    "projeto",
    "projetos",
    "empresa",
    "cliente",
    "clientes",
    "servico",
    "servicos",
    "consultoria",
    "desenvolvimento",
    "gestao",
    "analise",
    "dados",
];

pub fn rotulo_area(chave: &str) -> &'static str {
    match chave {
        "silvicultura" => "Silvicultura",
        "sistemas_inteligentes" => "Sistemas Inteligentes",
        "agroindustria" => "Agroindústria",
        "mecanizacao" => "Mecanização",
        _ => "Outros",
    }
}

fn chave_area(rotulo: &str) -> Option<&'static str> {
    let normalizado = normalizar(rotulo);
    for area in AREAS_ORDEM {
        if normalizado.contains(area.replace('_', " ").as_str())
            || normalizado.contains(rotulo_area(area).to_lowercase().as_str())
        {
            return Some(area);
        }
    }
    if normalizado.contains("sistema") || normalizado.contains("software") {
        return Some("sistemas_inteligentes");
    }
    if normalizado.contains("agro") {
        return Some("agroindustria");
    }
    if normalizado.contains("floresta") || normalizado.contains("silvi") {
        return Some("silvicultura");
    }
    if normalizado.contains("mecan") || normalizado.contains("maquina") {
        return Some("mecanizacao");
    }
    None
}

fn area_do_curso(curso: &str) -> Option<&'static str> {
    chave_area(curso)
}

// ---------------------------------------------------------------------------
// Utilidades matemáticas
// ---------------------------------------------------------------------------

fn sigmoide(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

fn cosseno(a: &[f64], b: &[f64]) -> f64 {
    let mut produto = 0.0;
    let mut norma_a = 0.0;
    let mut norma_b = 0.0;
    for (x, y) in a.iter().zip(b.iter()) {
        produto += x * y;
        norma_a += x * x;
        norma_b += y * y;
    }
    if norma_a <= 0.0 || norma_b <= 0.0 {
        return 0.0;
    }
    (produto / (norma_a.sqrt() * norma_b.sqrt())).clamp(0.0, 1.0)
}

fn contagem_tokens(texto: &str) -> HashMap<String, f64> {
    let mut contagem: HashMap<String, f64> = HashMap::new();
    for token in tokens(texto) {
        *contagem.entry(token).or_insert(0.0) += 1.0;
    }
    contagem
}

fn cosseno_tokens(a: &HashMap<String, f64>, b: &HashMap<String, f64>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let (menor, maior) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let mut produto = 0.0;
    for (token, peso) in menor {
        if let Some(outro) = maior.get(token) {
            produto += peso * outro;
        }
    }
    let norma_a: f64 = a.values().map(|v| v * v).sum::<f64>().sqrt();
    let norma_b: f64 = b.values().map(|v| v * v).sum::<f64>().sqrt();
    if norma_a <= 0.0 || norma_b <= 0.0 {
        return 0.0;
    }
    (produto / (norma_a * norma_b)).clamp(0.0, 1.0)
}

fn vetor_areas(scores: &HashMap<&'static str, f64>) -> Vec<f64> {
    let mut vetor: Vec<f64> = AREAS_ORDEM
        .iter()
        .map(|area| scores.get(area).copied().unwrap_or(0.0).max(0.0))
        .collect();
    let norma: f64 = vetor.iter().map(|v| v * v).sum::<f64>().sqrt();
    if norma > 0.0 {
        for valor in &mut vetor {
            *valor /= norma;
        }
    }
    vetor
}

fn areas_presentes(scores: &HashMap<&'static str, f64>) -> Vec<&'static str> {
    let mut pares: Vec<(&'static str, f64)> = AREAS_ORDEM
        .iter()
        .filter_map(|area| {
            scores
                .get(area)
                .copied()
                .filter(|v| *v > 0.0)
                .map(|v| (*area, v))
        })
        .collect();
    pares.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(b.0))
    });
    pares.into_iter().map(|(area, _)| area).collect()
}

// ---------------------------------------------------------------------------
// Datas (dias desde 1970-01-01) sem dependências externas
// ---------------------------------------------------------------------------

fn dias_desde_civil(ano: i64, mes: i64, dia: i64) -> i64 {
    let y = if mes <= 2 { ano - 1 } else { ano };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (mes + 9) % 12;
    let doy = (153 * mp + 2) / 5 + dia - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parse_data(data: &str) -> Option<i64> {
    let partes: Vec<&str> = data.trim().get(0..10)?.split('-').collect();
    if partes.len() != 3 {
        return None;
    }
    let ano: i64 = partes[0].parse().ok()?;
    let mes: i64 = partes[1].parse().ok()?;
    let dia: i64 = partes[2].parse().ok()?;
    if !(1..=12).contains(&mes) || !(1..=31).contains(&dia) {
        return None;
    }
    Some(dias_desde_civil(ano, mes, dia))
}

fn hoje_dias() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Rede neural MLP 8-8-1
// ---------------------------------------------------------------------------

const ENTRADAS: usize = 8;
const OCULTOS: usize = 8;

const NOMES_FEATURES: [&str; ENTRADAS] = [
    "Aderência de área",
    "Volume de informações",
    "Potencial financeiro do cliente",
    "Histórico de projetos",
    "Estágio da prospecção",
    "Recência da captação",
    "Capacidade da equipe",
    "Conversão histórica do cliente",
];

const PESOS_PRIOR: [f64; ENTRADAS] = [1.6, 0.6, 0.7, 0.5, 1.2, 0.6, 0.5, 0.6];
const BIAS_PRIOR: f64 = -2.2;

#[derive(Clone, Debug)]
pub struct Mlp {
    w1: Vec<Vec<f64>>, // [ocultos][entradas]
    b1: Vec<f64>,
    w2: Vec<f64>, // [ocultos]
    b2: f64,
}

impl Mlp {
    /// Rede com pesos priors: camada oculta aplica tanh e a saída combina os
    /// pesos heurísticos de cada feature.
    pub fn com_priors() -> Self {
        let mut w1 = vec![vec![0.0; ENTRADAS]; OCULTOS];
        let mut b1 = vec![0.0; OCULTOS];
        let mut w2 = vec![0.0; OCULTOS];
        for i in 0..OCULTOS.min(ENTRADAS) {
            w1[i][i] = 1.0;
            w2[i] = PESOS_PRIOR[i];
            b1[i] = 0.0;
        }
        Self {
            w1,
            b1,
            w2,
            b2: BIAS_PRIOR,
        }
    }

    pub fn forward(&self, x: &[f64]) -> (f64, Vec<f64>) {
        let mut ocultos = vec![0.0; OCULTOS];
        for j in 0..OCULTOS {
            let mut z = self.b1[j];
            for i in 0..ENTRADAS.min(x.len()) {
                z += self.w1[j][i] * x[i];
            }
            ocultos[j] = z.tanh();
        }
        let mut saida = self.b2;
        for j in 0..OCULTOS {
            saida += self.w2[j] * ocultos[j];
        }
        (sigmoide(saida), ocultos)
    }

    pub fn prever(&self, x: &[f64]) -> f64 {
        self.forward(x).0
    }

    /// Treina com SGD online e backpropagation. Devolve a acurácia final.
    pub fn treinar(&mut self, exemplos: &[(Vec<f64>, f64)], epocas: usize, taxa: f64) -> f64 {
        if exemplos.is_empty() {
            return 0.0;
        }
        for _ in 0..epocas {
            for (x, alvo) in exemplos {
                let (saida, ocultos) = self.forward(x);
                let delta_saida = saida - alvo;

                let mut grad_w2 = vec![0.0; OCULTOS];
                for j in 0..OCULTOS {
                    grad_w2[j] = delta_saida * ocultos[j];
                }

                let mut delta_oculto = vec![0.0; OCULTOS];
                for j in 0..OCULTOS {
                    delta_oculto[j] = delta_saida * self.w2[j] * (1.0 - ocultos[j] * ocultos[j]);
                }

                for j in 0..OCULTOS {
                    self.w2[j] -= taxa * (grad_w2[j] + 0.0001 * self.w2[j]);
                }
                self.b2 -= taxa * delta_saida;

                for j in 0..OCULTOS {
                    for i in 0..ENTRADAS.min(x.len()) {
                        self.w1[j][i] -= taxa * (delta_oculto[j] * x[i] + 0.0001 * self.w1[j][i]);
                    }
                    self.b1[j] -= taxa * delta_oculto[j];
                }
            }
        }

        let acertos = exemplos
            .iter()
            .filter(|(x, alvo)| {
                let p = self.prever(x);
                (p >= 0.5) == (*alvo >= 0.5)
            })
            .count();
        acertos as f64 / exemplos.len() as f64
    }
}

// ---------------------------------------------------------------------------
// Leitura do banco
// ---------------------------------------------------------------------------

struct Cliente {
    id: i32,
    nome: String,
    endereco: String,
    contato: String,
}

struct Projeto {
    id: i32,
    titulo: String,
    descricao: String,
    cliente_id: i32,
    status: String,
    valor: f64,
    areas: Vec<String>,
}

struct Prospeccao {
    id: i32,
    cliente_id: i32,
    status: String,
    tags: String,
    noticias: String,
    data_captacao: String,
    observacoes_ml: String,
}

struct Colaborador {
    id: i32,
    nome: String,
    curso: String,
    periodo: i32,
    skills: String,
    areas_interesse: String,
    horas_aacc: i32,
    ativo: bool,
}

struct Alocacao {
    colaborador_id: i32,
    projeto_id: i32,
    horas: i32,
}

struct DadosBanco {
    clientes: Vec<Cliente>,
    projetos: Vec<Projeto>,
    prospeccoes: Vec<Prospeccao>,
    colaboradores: Vec<Colaborador>,
    alocacoes: Vec<Alocacao>,
}

fn texto_opt(linha: &rusqlite::Row, indice: usize) -> rusqlite::Result<String> {
    Ok(linha.get::<_, Option<String>>(indice)?.unwrap_or_default())
}

fn carregar_banco(conexao: &Connection) -> Result<DadosBanco, Box<dyn Error>> {
    let mut clientes = Vec::new();
    {
        let mut stmt = conexao.prepare(
            "SELECT id, razao_social, COALESCE(endereco, ''), COALESCE(contato_responsavel, '')
             FROM clientes ORDER BY id",
        )?;
        let linhas = stmt.query_map([], |l| {
            Ok(Cliente {
                id: l.get(0)?,
                nome: texto_opt(l, 1)?,
                endereco: texto_opt(l, 2)?,
                contato: texto_opt(l, 3)?,
            })
        })?;
        for linha in linhas {
            clientes.push(linha?);
        }
    }

    let mut projetos = Vec::new();
    {
        let mut stmt = conexao.prepare(
            "SELECT id, titulo, COALESCE(descricao, ''), cliente_id, COALESCE(status, 'pendente'),
                    COALESCE(valor, 0)
             FROM projetos ORDER BY id",
        )?;
        let linhas = stmt.query_map([], |l| {
            Ok(Projeto {
                id: l.get(0)?,
                titulo: texto_opt(l, 1)?,
                descricao: texto_opt(l, 2)?,
                cliente_id: l.get(3)?,
                status: texto_opt(l, 4)?,
                valor: l.get(5)?,
                areas: Vec::new(),
            })
        })?;
        for linha in linhas {
            projetos.push(linha?);
        }
    }

    // Áreas dos projetos (tabela pode não existir em bancos antigos).
    if let Ok(mut stmt) = conexao.prepare(
        "SELECT pa.projeto_id, a.nome
         FROM projeto_areas pa
         JOIN area_atuacoes a ON a.id = pa.area_atuacao_id",
    ) {
        if let Ok(linhas) = stmt.query_map([], |l| Ok((l.get::<_, i32>(0)?, texto_opt(l, 1)?))) {
            for linha in linhas.flatten() {
                if let Some(projeto) = projetos.iter_mut().find(|p| p.id == linha.0) {
                    projeto.areas.push(linha.1);
                }
            }
        }
    }

    let mut prospeccoes = Vec::new();
    {
        let mut stmt = conexao.prepare(
            "SELECT id, cliente_id, COALESCE(status, 'pendente'), COALESCE(tags, ''),
                    COALESCE(noticias, ''), COALESCE(data_captacao, ''), COALESCE(observacoes_ml, '')
             FROM prospeccoes ORDER BY id",
        )?;
        let linhas = stmt.query_map([], |l| {
            Ok(Prospeccao {
                id: l.get(0)?,
                cliente_id: l.get(1)?,
                status: texto_opt(l, 2)?,
                tags: texto_opt(l, 3)?,
                noticias: texto_opt(l, 4)?,
                data_captacao: texto_opt(l, 5)?,
                observacoes_ml: texto_opt(l, 6)?,
            })
        })?;
        for linha in linhas {
            prospeccoes.push(linha?);
        }
    }

    let mut colaboradores = Vec::new();
    {
        let mut stmt = conexao.prepare(
            "SELECT id, nome, COALESCE(curso, ''), CAST(COALESCE(periodo, '0') AS INTEGER),
                    COALESCE(skills, ''), COALESCE(areas_interesse, ''),
                    COALESCE(CAST(horas_aacc AS INTEGER), 0), COALESCE(CAST(ativo AS INTEGER), 1)
             FROM colaboradores ORDER BY nome",
        )?;
        let linhas = stmt.query_map([], |l| {
            Ok(Colaborador {
                id: l.get(0)?,
                nome: texto_opt(l, 1)?,
                curso: texto_opt(l, 2)?,
                periodo: l.get(3)?,
                skills: texto_opt(l, 4)?,
                areas_interesse: texto_opt(l, 5)?,
                horas_aacc: l.get(6)?,
                ativo: l.get::<_, i32>(7)? != 0,
            })
        })?;
        for linha in linhas {
            colaboradores.push(linha?);
        }
    }

    let mut alocacoes = Vec::new();
    if let Ok(mut stmt) = conexao.prepare(
        "SELECT colaborador_id, projeto_id, COALESCE(horas_alocadas, 0) FROM prestador_servicos",
    ) {
        if let Ok(linhas) = stmt.query_map([], |l| {
            Ok(Alocacao {
                colaborador_id: l.get(0)?,
                projeto_id: l.get(1)?,
                horas: l.get(2)?,
            })
        }) {
            for linha in linhas.flatten() {
                alocacoes.push(linha);
            }
        }
    }

    Ok(DadosBanco {
        clientes,
        projetos,
        prospeccoes,
        colaboradores,
        alocacoes,
    })
}

// ---------------------------------------------------------------------------
// Perfis e matching
// ---------------------------------------------------------------------------

struct PerfilNecessidade {
    scores: HashMap<&'static str, f64>,
    areas_vec: Vec<f64>,
    areas_top: Vec<&'static str>,
    tokens: HashMap<String, f64>,
}

fn perfil_necessidade(texto: &str) -> PerfilNecessidade {
    let scores = pontuar_areas(texto);
    PerfilNecessidade {
        areas_vec: vetor_areas(&scores),
        areas_top: areas_presentes(&scores),
        tokens: contagem_tokens(texto),
        scores,
    }
}

struct AlunoPerfil {
    id: i32,
    nome: String,
    curso: String,
    periodo: i32,
    horas_disponiveis: i32,
    areas_scores: HashMap<&'static str, f64>,
    areas_vec: Vec<f64>,
    areas_top: Vec<&'static str>,
    tokens: HashMap<String, f64>,
    projetos_count: i32,
}

fn montar_alunos(dados: &DadosBanco) -> Vec<AlunoPerfil> {
    let projetos_por_id: HashMap<i32, &Projeto> =
        dados.projetos.iter().map(|p| (p.id, p)).collect();

    dados
        .colaboradores
        .iter()
        .filter(|c| c.ativo)
        .map(|colaborador| {
            let mut scores: HashMap<&'static str, f64> = HashMap::new();
            if let Some(area) = area_do_curso(&colaborador.curso) {
                *scores.entry(area).or_insert(0.0) += 1.2;
            }

            let texto_perfil = format!(
                "{} {} {}",
                colaborador.curso, colaborador.skills, colaborador.areas_interesse
            );
            for (area, peso) in pontuar_areas(&texto_perfil) {
                *scores.entry(area).or_insert(0.0) += peso * 0.8;
            }

            let mut texto_historico = texto_perfil.clone();
            let mut projetos_count = 0;
            for alocacao in dados
                .alocacoes
                .iter()
                .filter(|a| a.colaborador_id == colaborador.id)
            {
                if let Some(projeto) = projetos_por_id.get(&alocacao.projeto_id) {
                    projetos_count += 1;
                    for area_nome in &projeto.areas {
                        if let Some(area) = chave_area(area_nome) {
                            *scores.entry(area).or_insert(0.0) += 0.5;
                        }
                    }
                    texto_historico.push_str(&format!(
                        " {} {} {}",
                        projeto.titulo,
                        projeto.descricao,
                        projeto.areas.join(" ")
                    ));
                }
            }

            let horas_disponiveis = if colaborador.ativo {
                (LIMITE_HORAS - colaborador.horas_aacc as f64).max(0.0) as i32
            } else {
                0
            };

            AlunoPerfil {
                id: colaborador.id,
                nome: colaborador.nome.clone(),
                curso: colaborador.curso.clone(),
                periodo: colaborador.periodo,
                horas_disponiveis,
                areas_vec: vetor_areas(&scores),
                areas_top: areas_presentes(&scores),
                areas_scores: scores,
                tokens: contagem_tokens(&texto_historico),
                projetos_count,
            }
        })
        .collect()
}

fn recomendar_alunos(
    necessidade: &PerfilNecessidade,
    alunos: &[AlunoPerfil],
    limite: usize,
) -> Vec<Value> {
    let tem_areas = !necessidade.areas_top.is_empty();
    let mut candidatos: Vec<(f64, &AlunoPerfil, f64, f64, Vec<&'static str>, Vec<String>)> =
        Vec::new();

    for aluno in alunos {
        if aluno.horas_disponiveis <= 0 {
            continue;
        }
        let area_sim = cosseno(&necessidade.areas_vec, &aluno.areas_vec);
        let skill_sim = cosseno_tokens(&necessidade.tokens, &aluno.tokens);
        let disponibilidade = (aluno.horas_disponiveis as f64 / 240.0).clamp(0.0, 1.0);
        let experiencia = (aluno.projetos_count as f64 / 3.0).clamp(0.0, 1.0);

        let score = if tem_areas {
            0.55 * area_sim + 0.25 * skill_sim + 0.12 * disponibilidade + 0.08 * experiencia
        } else {
            0.55 * skill_sim + 0.25 * area_sim + 0.12 * disponibilidade + 0.08 * experiencia
        };

        let mut areas_comuns: Vec<&'static str> = necessidade
            .areas_top
            .iter()
            .filter(|area| aluno.areas_scores.get(*area).copied().unwrap_or(0.0) > 0.0)
            .copied()
            .collect();
        areas_comuns.truncate(4);

        let mut skills_comuns: Vec<String> = necessidade
            .tokens
            .keys()
            .filter(|token| !TERMOS_GENERICOS.contains(&token.as_str()))
            .filter(|token| aluno.tokens.contains_key(*token))
            .cloned()
            .collect();
        skills_comuns.sort();
        skills_comuns.truncate(5);

        candidatos.push((
            score,
            aluno,
            area_sim,
            skill_sim,
            areas_comuns,
            skills_comuns,
        ));
    }

    candidatos.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.1.horas_disponiveis.cmp(&a.1.horas_disponiveis))
            .then_with(|| a.1.nome.cmp(&b.1.nome))
    });

    candidatos
        .into_iter()
        .take(limite)
        .map(
            |(score, aluno, area_sim, skill_sim, areas_comuns, skills_comuns)| {
                let aderencia = (score * 1000.0).round() / 10.0;
                let mut justificativa = Vec::new();
                if !areas_comuns.is_empty() {
                    let nomes: Vec<&str> = areas_comuns.iter().map(|a| rotulo_area(a)).collect();
                    justificativa.push(format!("Áreas em comum: {}", nomes.join(", ")));
                }
                if !skills_comuns.is_empty() {
                    justificativa.push(format!("Skills em comum: {}", skills_comuns.join(", ")));
                }
                justificativa.push(format!("{}h disponíveis", aluno.horas_disponiveis));
                if aluno.projetos_count > 0 {
                    justificativa.push(format!("{} projeto(s) na EJ", aluno.projetos_count));
                }

                json!({
                    "id": aluno.id,
                    "nome": aluno.nome,
                    "curso": aluno.curso,
                    "periodo": aluno.periodo,
                    "aderencia": aderencia,
                    "similaridade_area": (area_sim * 1000.0).round() / 1000.0,
                    "similaridade_skills": (skill_sim * 1000.0).round() / 1000.0,
                    "horas_disponiveis": aluno.horas_disponiveis,
                    "areas_comuns": areas_comuns.iter().map(|a| rotulo_area(a)).collect::<Vec<_>>(),
                    "skills_comuns": skills_comuns,
                    "justificativa": justificativa.join(" · "),
                })
            },
        )
        .collect()
}

// ---------------------------------------------------------------------------
// Features e inferência de propensão
// ---------------------------------------------------------------------------

fn status_score(status: &str) -> f64 {
    match status {
        "convertido" => 1.0,
        "analisando" => 0.65,
        "pendente" => 0.45,
        "perdido" => 0.0,
        _ => 0.45,
    }
}

fn recencia_score(data: &str) -> f64 {
    match parse_data(data) {
        Some(dias) => (1.0 - (hoje_dias() - dias).max(0) as f64 / 180.0).clamp(0.0, 1.0),
        None => 0.5,
    }
}

fn capacidade_equipe(alunos: &[AlunoPerfil]) -> f64 {
    if alunos.is_empty() {
        return 0.0;
    }
    let disponivel: f64 = alunos.iter().map(|a| a.horas_disponiveis as f64).sum();
    (disponivel / (LIMITE_HORAS * alunos.len() as f64)).clamp(0.0, 1.0)
}

fn features_prospeccao(
    prospeccao: &Prospeccao,
    cliente: &Cliente,
    projetos_cliente: &[&Projeto],
    prospeccoes_cliente: &[&Prospeccao],
    capacidade: f64,
) -> Vec<f64> {
    let texto = texto_necessidade_cliente(
        cliente,
        projetos_cliente,
        prospeccoes_cliente,
        Some(prospeccao),
    );
    let scores = pontuar_areas(&texto);
    let area_forca = (scores.values().copied().fold(0.0_f64, f64::max) / 4.0).clamp(0.0, 1.0);
    let volume = (tokens(&texto).len() as f64 / 50.0).clamp(0.0, 1.0);

    let valor_total: f64 = projetos_cliente.iter().map(|p| p.valor).sum();
    let valor_cliente = ((1.0 + valor_total).ln() / (1.0 + 100_000.0_f64).ln()).clamp(0.0, 1.0);
    let projetos_count = (projetos_cliente.len() as f64 / 5.0).clamp(0.0, 1.0);

    let convertidas = prospeccoes_cliente
        .iter()
        .filter(|p| p.status == "convertido")
        .count();
    let conversao = if prospeccoes_cliente.is_empty() {
        0.3
    } else {
        convertidas as f64 / prospeccoes_cliente.len() as f64
    };

    vec![
        area_forca,
        volume,
        valor_cliente,
        projetos_count,
        status_score(&prospeccao.status),
        recencia_score(&prospeccao.data_captacao),
        capacidade,
        conversao,
    ]
}

fn texto_necessidade_cliente(
    cliente: &Cliente,
    projetos: &[&Projeto],
    prospeccoes: &[&Prospeccao],
    prospeccao_extra: Option<&Prospeccao>,
) -> String {
    let mut partes = vec![
        cliente.nome.clone(),
        cliente.endereco.clone(),
        cliente.contato.clone(),
    ];
    for projeto in projetos {
        partes.push(projeto.titulo.clone());
        partes.push(projeto.descricao.clone());
        partes.extend(projeto.areas.iter().cloned());
    }
    for prospeccao in prospeccoes {
        partes.push(prospeccao.tags.clone());
        partes.push(prospeccao.noticias.clone());
    }
    if let Some(prospeccao) = prospeccao_extra {
        partes.push(prospeccao.tags.clone());
        partes.push(prospeccao.noticias.clone());
    }
    partes.join(" ")
}

fn fatores(features: &[f64]) -> Vec<Value> {
    let descricoes = [
        "Palavras-chave de área nos dados do cliente e da prospecção",
        "Quantidade de tags/notícias/descrições disponíveis para análise",
        "Valor histórico dos projetos do cliente",
        "Quantidade de projetos já realizados com o cliente",
        "Posição no funil (pendente, analisando, convertido ou perdido)",
        "Quão recente foi a captação da prospecção",
        "Horas disponíveis da equipe em relação ao limite de 480h por aluno",
        "Proporção de prospecções já convertidas deste cliente",
    ];
    NOMES_FEATURES
        .iter()
        .zip(PESOS_PRIOR.iter())
        .zip(features.iter())
        .zip(descricoes.iter())
        .map(|(((nome, peso), valor), descricao)| {
            json!({
                "nome": nome,
                "valor": (valor * 1000.0).round() / 1000.0,
                "impacto": (peso * valor * 1000.0).round() / 1000.0,
                "descricao": descricao,
            })
        })
        .collect()
}

fn nivel(probabilidade: f64) -> &'static str {
    if probabilidade >= 65.0 {
        "alta"
    } else if probabilidade >= 40.0 {
        "media"
    } else {
        "baixa"
    }
}

// ---------------------------------------------------------------------------
// Geração do JSON de inteligência
// ---------------------------------------------------------------------------

pub fn gerar_inteligencia(conexao: &Connection) -> Result<Value, Box<dyn Error>> {
    let dados = carregar_banco(conexao)?;
    let alunos = montar_alunos(&dados);
    let capacidade = capacidade_equipe(&alunos);

    let projetos_por_cliente: HashMap<i32, Vec<&Projeto>> = {
        let mut mapa: HashMap<i32, Vec<&Projeto>> = HashMap::new();
        for projeto in &dados.projetos {
            mapa.entry(projeto.cliente_id).or_default().push(projeto);
        }
        mapa
    };
    let prospeccoes_por_cliente: HashMap<i32, Vec<&Prospeccao>> = {
        let mut mapa: HashMap<i32, Vec<&Prospeccao>> = HashMap::new();
        for prospeccao in &dados.prospeccoes {
            mapa.entry(prospeccao.cliente_id)
                .or_default()
                .push(prospeccao);
        }
        mapa
    };
    let clientes_por_id: HashMap<i32, &Cliente> =
        dados.clientes.iter().map(|c| (c.id, c)).collect();
    let vazio_projetos: Vec<&Projeto> = Vec::new();
    let vazio_prospeccoes: Vec<&Prospeccao> = Vec::new();

    // 1) Treino (ou priors) da MLP com prospecções rotuladas.
    let mut exemplos_treino: Vec<(Vec<f64>, f64)> = Vec::new();
    for prospeccao in &dados.prospeccoes {
        if prospeccao.status != "convertido" && prospeccao.status != "perdido" {
            continue;
        }
        let Some(cliente) = clientes_por_id.get(&prospeccao.cliente_id) else {
            continue;
        };
        let projetos_cliente = projetos_por_cliente
            .get(&prospeccao.cliente_id)
            .unwrap_or(&vazio_projetos);
        let prospeccoes_cliente = prospeccoes_por_cliente
            .get(&prospeccao.cliente_id)
            .unwrap_or(&vazio_prospeccoes);
        let features = features_prospeccao(
            prospeccao,
            cliente,
            projetos_cliente,
            prospeccoes_cliente,
            capacidade,
        );
        let alvo = if prospeccao.status == "convertido" {
            1.0
        } else {
            0.0
        };
        exemplos_treino.push((features, alvo));
    }

    let tem_positivo = exemplos_treino.iter().any(|(_, y)| *y >= 0.5);
    let tem_negativo = exemplos_treino.iter().any(|(_, y)| *y < 0.5);
    let mut modelo = Mlp::com_priors();
    let treinado = exemplos_treino.len() >= 4 && tem_positivo && tem_negativo;
    let acuracia = if treinado {
        modelo.treinar(&exemplos_treino, 400, 0.05)
    } else {
        0.0
    };

    // 2) Inferência por prospecção.
    let mut prospeccoes_json: Vec<Value> = Vec::new();
    for prospeccao in &dados.prospeccoes {
        let Some(cliente) = clientes_por_id.get(&prospeccao.cliente_id) else {
            continue;
        };
        let projetos_cliente = projetos_por_cliente
            .get(&prospeccao.cliente_id)
            .unwrap_or(&vazio_projetos);
        let prospeccoes_cliente = prospeccoes_por_cliente
            .get(&prospeccao.cliente_id)
            .unwrap_or(&vazio_prospeccoes);
        let features = features_prospeccao(
            prospeccao,
            cliente,
            projetos_cliente,
            prospeccoes_cliente,
            capacidade,
        );
        let probabilidade = (modelo.prever(&features) * 1000.0).round() / 10.0;

        let texto = texto_necessidade_cliente(
            cliente,
            projetos_cliente,
            prospeccoes_cliente,
            Some(prospeccao),
        );
        let necessidade = perfil_necessidade(&texto);
        let recomendados = recomendar_alunos(&necessidade, &alunos, 3);

        prospeccoes_json.push(json!({
            "id": prospeccao.id,
            "cliente_id": cliente.id,
            "cliente": cliente.nome,
            "status": prospeccao.status,
            "probabilidade": probabilidade,
            "nivel": nivel(probabilidade),
            "areas": necessidade.areas_top.iter().take(3).map(|a| rotulo_area(a)).collect::<Vec<_>>(),
            "tags": prospeccao.tags,
            "noticias": prospeccao.noticias,
            "data_captacao": prospeccao.data_captacao,
            "observacoes_ml": prospeccao.observacoes_ml,
            "fatores": fatores(&features),
            "alunos_recomendados": recomendados,
        }));
    }
    prospeccoes_json.sort_by(|a, b| {
        let pa = a["probabilidade"].as_f64().unwrap_or(0.0);
        let pb = b["probabilidade"].as_f64().unwrap_or(0.0);
        pb.partial_cmp(&pa).unwrap_or(std::cmp::Ordering::Equal)
    });

    // 3) Perfil e potencial por cliente.
    let mut clientes_json: Vec<Value> = Vec::new();
    for cliente in &dados.clientes {
        let projetos_cliente = projetos_por_cliente
            .get(&cliente.id)
            .unwrap_or(&vazio_projetos);
        let prospeccoes_cliente = prospeccoes_por_cliente
            .get(&cliente.id)
            .unwrap_or(&vazio_prospeccoes);
        let texto = texto_necessidade_cliente(cliente, projetos_cliente, prospeccoes_cliente, None);
        let necessidade = perfil_necessidade(&texto);

        let valor_total: f64 = projetos_cliente.iter().map(|p| p.valor).sum();
        let ativos = projetos_cliente
            .iter()
            .filter(|p| matches!(p.status.as_str(), "pendente" | "aprovado" | "em_andamento"))
            .count();
        let convertidas = prospeccoes_cliente
            .iter()
            .filter(|p| p.status == "convertido")
            .count();
        let status_cliente = if ativos > 0 { 0.7 } else { 0.4 };
        let conversao = if prospeccoes_cliente.is_empty() {
            0.3
        } else {
            convertidas as f64 / prospeccoes_cliente.len() as f64
        };
        let features_cliente = vec![
            (necessidade.scores.values().copied().fold(0.0_f64, f64::max) / 4.0).clamp(0.0, 1.0),
            (tokens(&texto).len() as f64 / 50.0).clamp(0.0, 1.0),
            ((1.0 + valor_total).ln() / (1.0 + 100_000.0_f64).ln()).clamp(0.0, 1.0),
            (projetos_cliente.len() as f64 / 5.0).clamp(0.0, 1.0),
            status_cliente,
            0.5,
            capacidade,
            conversao,
        ];
        let mut potencial = (modelo.prever(&features_cliente) * 1000.0).round() / 10.0;
        for prospeccao in prospeccoes_cliente {
            if let Some(item) = prospeccoes_json
                .iter()
                .find(|p| p["id"].as_i64() == Some(prospeccao.id as i64))
            {
                if let Some(prob) = item["probabilidade"].as_f64() {
                    potencial = potencial.max(prob);
                }
            }
        }

        let recomendados = recomendar_alunos(&necessidade, &alunos, 3);
        clientes_json.push(json!({
            "id": cliente.id,
            "nome": cliente.nome,
            "potencial": potencial,
            "nivel": nivel(potencial),
            "areas": necessidade.areas_top.iter().take(3).map(|a| rotulo_area(a)).collect::<Vec<_>>(),
            "projetos": projetos_cliente.len(),
            "projetos_ativos": ativos,
            "valor_total": (valor_total * 100.0).round() / 100.0,
            "prospeccoes": prospeccoes_cliente.len(),
            "convertidas": convertidas,
            "alunos_recomendados": recomendados,
        }));
    }
    clientes_json.sort_by(|a, b| {
        let pa = a["potencial"].as_f64().unwrap_or(0.0);
        let pb = b["potencial"].as_f64().unwrap_or(0.0);
        pb.partial_cmp(&pa).unwrap_or(std::cmp::Ordering::Equal)
    });

    // 4) Prestações: projetos, horas alocadas e recomendações de equipe.
    let mut projetos_json: Vec<Value> = Vec::new();
    for projeto in &dados.projetos {
        let cliente_nome = clientes_por_id
            .get(&projeto.cliente_id)
            .map(|c| c.nome.clone())
            .unwrap_or_default();

        let alocacoes_projeto: Vec<&Alocacao> = dados
            .alocacoes
            .iter()
            .filter(|a| a.projeto_id == projeto.id)
            .collect();
        let horas_alocadas: i32 = alocacoes_projeto.iter().map(|a| a.horas).sum();
        let alunos_alocados: Vec<Value> = alocacoes_projeto
            .iter()
            .filter_map(|alocacao| {
                dados
                    .colaboradores
                    .iter()
                    .find(|c| c.id == alocacao.colaborador_id)
                    .map(|c| {
                        json!({
                            "id": c.id,
                            "nome": c.nome,
                            "curso": c.curso,
                            "horas": alocacao.horas,
                        })
                    })
            })
            .collect();
        let ids_alocados: HashSet<i32> =
            alocacoes_projeto.iter().map(|a| a.colaborador_id).collect();

        let texto = format!(
            "{} {} {} {}",
            projeto.titulo,
            projeto.descricao,
            projeto.areas.join(" "),
            cliente_nome
        );
        let mut scores: HashMap<&'static str, f64> = HashMap::new();
        for area_nome in &projeto.areas {
            if let Some(area) = chave_area(area_nome) {
                *scores.entry(area).or_insert(0.0) += 2.0;
            }
        }
        for (area, peso) in pontuar_areas(&texto) {
            *scores.entry(area).or_insert(0.0) += peso;
        }
        let necessidade = PerfilNecessidade {
            areas_vec: vetor_areas(&scores),
            areas_top: areas_presentes(&scores),
            tokens: contagem_tokens(&texto),
            scores,
        };
        let disponiveis: Vec<AlunoPerfil> = alunos
            .iter()
            .filter(|a| !ids_alocados.contains(&a.id))
            .map(|a| AlunoPerfil {
                id: a.id,
                nome: a.nome.clone(),
                curso: a.curso.clone(),
                periodo: a.periodo,
                horas_disponiveis: a.horas_disponiveis,
                areas_scores: a.areas_scores.clone(),
                areas_vec: a.areas_vec.clone(),
                areas_top: a.areas_top.clone(),
                tokens: a.tokens.clone(),
                projetos_count: a.projetos_count,
            })
            .collect();
        let recomendados = recomendar_alunos(&necessidade, &disponiveis, 3);

        projetos_json.push(json!({
            "id": projeto.id,
            "titulo": projeto.titulo,
            "cliente": cliente_nome,
            "status": projeto.status,
            "valor": (projeto.valor * 100.0).round() / 100.0,
            "areas": necessidade.areas_top.iter().take(3).map(|a| rotulo_area(a)).collect::<Vec<_>>(),
            "horas_alocadas": horas_alocadas,
            "alunos_alocados": alunos_alocados,
            "alunos_recomendados": recomendados,
        }));
    }
    projetos_json.sort_by(|a, b| {
        let pa = a["titulo"].as_str().unwrap_or("");
        let pb = b["titulo"].as_str().unwrap_or("");
        pa.cmp(pb)
    });

    // 5) Resumo de prestações por área e por curso.
    let mut por_area: Vec<Value> = Vec::new();
    for area in AREAS_ORDEM {
        let mut projetos_area: HashSet<i32> = HashSet::new();
        let mut alunos_area: HashSet<i32> = HashSet::new();
        let mut horas_area = 0i32;
        for projeto in &dados.projetos {
            let pertence = projeto
                .areas
                .iter()
                .any(|nome| chave_area(nome) == Some(area))
                || pontuar_areas(&format!("{} {}", projeto.titulo, projeto.descricao))
                    .contains_key(area);
            if !pertence {
                continue;
            }
            projetos_area.insert(projeto.id);
            for alocacao in dados
                .alocacoes
                .iter()
                .filter(|a| a.projeto_id == projeto.id)
            {
                horas_area += alocacao.horas;
                alunos_area.insert(alocacao.colaborador_id);
            }
        }
        if !projetos_area.is_empty() {
            por_area.push(json!({
                "area": rotulo_area(area),
                "projetos": projetos_area.len(),
                "horas": horas_area,
                "alunos": alunos_area.len(),
            }));
        }
    }

    let mut horas_curso: HashMap<String, i32> = HashMap::new();
    for alocacao in &dados.alocacoes {
        if let Some(colaborador) = dados
            .colaboradores
            .iter()
            .find(|c| c.id == alocacao.colaborador_id)
        {
            *horas_curso.entry(colaborador.curso.clone()).or_insert(0) += alocacao.horas;
        }
    }
    let mut por_curso: Vec<Value> = horas_curso
        .into_iter()
        .map(|(curso, horas)| json!({ "curso": curso, "horas": horas }))
        .collect();
    por_curso.sort_by(|a, b| {
        b["horas"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&a["horas"].as_i64().unwrap_or(0))
    });

    // 6) Lista de alunos disponíveis (para a aba de perfis).
    let mut alunos_json: Vec<Value> = alunos
        .iter()
        .map(|aluno| {
            json!({
                "id": aluno.id,
                "nome": aluno.nome,
                "curso": aluno.curso,
                "periodo": aluno.periodo,
                "horas_disponiveis": aluno.horas_disponiveis,
                "projetos_count": aluno.projetos_count,
                "areas": aluno.areas_top.iter().map(|a| rotulo_area(a)).collect::<Vec<_>>(),
            })
        })
        .collect();
    alunos_json.sort_by(|a, b| {
        b["horas_disponiveis"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&a["horas_disponiveis"].as_i64().unwrap_or(0))
    });

    // 7) Resumo geral.
    let alunos_disponiveis = alunos.iter().filter(|a| a.horas_disponiveis > 0).count();
    let horas_disponiveis: i32 = alunos.iter().map(|a| a.horas_disponiveis).sum();
    let probabilidade_media = if prospeccoes_json.is_empty() {
        0.0
    } else {
        let soma: f64 = prospeccoes_json
            .iter()
            .map(|p| p["probabilidade"].as_f64().unwrap_or(0.0))
            .sum();
        (soma / prospeccoes_json.len() as f64 * 10.0).round() / 10.0
    };
    let alta_propensao = prospeccoes_json
        .iter()
        .filter(|p| p["nivel"].as_str() == Some("alta"))
        .count();
    let projetos_ativos = dados
        .projetos
        .iter()
        .filter(|p| matches!(p.status.as_str(), "pendente" | "aprovado" | "em_andamento"))
        .count();

    Ok(json!({
        "modelo": {
            "tipo": "Rede neural MLP 8-8-1 + similaridade de perfis (cosseno)",
            "amostras_treino": exemplos_treino.len(),
            "modo": if treinado { "treinado" } else { "priors" },
            "acuracia_treino": (acuracia * 1000.0).round() / 10.0,
            "features": NOMES_FEATURES,
        },
        "resumo": {
            "clientes": dados.clientes.len(),
            "prospeccoes": dados.prospeccoes.len(),
            "alunos_ativos": alunos.len(),
            "alunos_disponiveis": alunos_disponiveis,
            "horas_disponiveis": horas_disponiveis,
            "projetos_ativos": projetos_ativos,
            "probabilidade_media": probabilidade_media,
            "alta_propensao": alta_propensao,
        },
        "prospeccoes": prospeccoes_json,
        "clientes": clientes_json,
        "projetos": projetos_json,
        "prestacoes": {
            "por_area": por_area,
            "horas_por_curso": por_curso,
        },
        "alunos": alunos_json,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemplo(x: [f64; ENTRADAS], y: f64) -> (Vec<f64>, f64) {
        (x.to_vec(), y)
    }

    #[test]
    fn mlp_aprende_separacao_simples() {
        let mut rede = Mlp::com_priors();
        let positivos = exemplo([0.9, 0.9, 0.8, 0.8, 1.0, 0.9, 0.8, 0.9], 1.0);
        let negativos = exemplo([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.0);
        let acuracia = rede.treinar(&[positivos.clone(), negativos.clone()], 200, 0.05);
        assert_eq!(acuracia, 1.0);
        assert!(rede.prever(&positivos.0) > 0.8);
        assert!(rede.prever(&negativos.0) < 0.2);
    }

    #[test]
    fn prior_prioriza_area_e_estagio() {
        let rede = Mlp::com_priors();
        let forte = rede.prever(&[0.9, 0.7, 0.8, 0.7, 0.65, 0.9, 0.8, 0.5]);
        let fraco = rede.prever(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert!(forte > 0.7);
        assert!(fraco < 0.2);
        assert!(forte > fraco);
    }

    #[test]
    fn dias_desde_civil_confere_com_epoca() {
        assert_eq!(dias_desde_civil(1970, 1, 1), 0);
        assert_eq!(dias_desde_civil(2000, 1, 1), 10_957);
        assert_eq!(parse_data("2026-12-21").map(|d| d > 0), Some(true));
        assert_eq!(parse_data(""), None);
    }

    #[test]
    fn cosseno_de_vetores_e_tokens() {
        assert!((cosseno(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-9);
        assert_eq!(cosseno(&[1.0, 0.0], &[0.0, 1.0]), 0.0);
        let a = contagem_tokens("floresta manejo floresta");
        let b = contagem_tokens("manejo floresta");
        assert!(cosseno_tokens(&a, &b) > 0.9);
    }

    #[test]
    fn areas_presentes_ordenadas_por_peso() {
        let mut scores = HashMap::new();
        scores.insert("silvicultura", 2.0);
        scores.insert("agroindustria", 5.0);
        assert_eq!(
            areas_presentes(&scores),
            vec!["agroindustria", "silvicultura"]
        );
    }

    #[test]
    fn recomenda_aluno_com_area_e_horas() {
        let mut scores_silvi = HashMap::new();
        scores_silvi.insert("silvicultura", 3.0);
        let aluno_silvi = AlunoPerfil {
            id: 1,
            nome: "Aluno Silvi".into(),
            curso: "Tecnólogo em Silvicultura".into(),
            periodo: 3,
            horas_disponiveis: 400,
            areas_vec: vetor_areas(&scores_silvi),
            areas_top: vec!["silvicultura"],
            areas_scores: scores_silvi,
            tokens: contagem_tokens("floresta manejo"),
            projetos_count: 1,
        };
        let mut scores_sist = HashMap::new();
        scores_sist.insert("sistemas_inteligentes", 3.0);
        let aluno_sist = AlunoPerfil {
            id: 2,
            nome: "Aluno Sist".into(),
            curso: "Sistemas Inteligentes".into(),
            periodo: 3,
            horas_disponiveis: 400,
            areas_vec: vetor_areas(&scores_sist),
            areas_top: vec!["sistemas_inteligentes"],
            areas_scores: scores_sist,
            tokens: contagem_tokens("python api"),
            projetos_count: 0,
        };
        let necessidade = perfil_necessidade("manejo florestal e floresta");
        let recs = recomendar_alunos(&necessidade, &[aluno_sist, aluno_silvi], 2);
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0]["nome"], "Aluno Silvi");
        assert!(recs[0]["aderencia"].as_f64().unwrap() > recs[1]["aderencia"].as_f64().unwrap());
    }

    #[test]
    fn treina_quando_ha_rotulos_das_duas_classes() {
        let conexao = Connection::open_in_memory().unwrap();
        conexao
            .execute_batch(
                "CREATE TABLE clientes (id INTEGER PRIMARY KEY, razao_social TEXT, endereco TEXT, contato_responsavel TEXT);
                 CREATE TABLE projetos (id INTEGER PRIMARY KEY, titulo TEXT, descricao TEXT, cliente_id INTEGER, status TEXT, valor REAL);
                 CREATE TABLE projeto_areas (projeto_id INTEGER, area_atuacao_id INTEGER);
                 CREATE TABLE area_atuacoes (id INTEGER PRIMARY KEY, nome TEXT);
                 CREATE TABLE prospeccoes (id INTEGER PRIMARY KEY, cliente_id INTEGER, status TEXT, tags TEXT, noticias TEXT, data_captacao TEXT, observacoes_ml TEXT);
                 CREATE TABLE colaboradores (id INTEGER PRIMARY KEY, nome TEXT, curso TEXT, periodo TEXT, skills TEXT, areas_interesse TEXT, horas_aacc INTEGER, ativo INTEGER);
                 CREATE TABLE prestador_servicos (colaborador_id INTEGER, projeto_id INTEGER, horas_alocadas INTEGER);
                 INSERT INTO clientes VALUES (1, 'Cliente Florestal', 'Silvicultura', 'Contato');
                 INSERT INTO clientes VALUES (2, 'Cliente Sem Interesse', '', '');
                 INSERT INTO prospeccoes VALUES
                   (1, 1, 'convertido', 'silvicultura manejo', 'noticia', '2026-12-01', ''),
                   (2, 1, 'convertido', 'silvicultura floresta', 'noticia', '2026-12-02', ''),
                   (3, 2, 'perdido', '', '', '2025-01-01', ''),
                   (4, 2, 'perdido', '', '', '2025-01-02', '');",
            )
            .unwrap();
        let valor = gerar_inteligencia(&conexao).unwrap();
        assert_eq!(valor["modelo"]["modo"], "treinado");
        assert_eq!(valor["modelo"]["amostras_treino"], 4);
        assert!(
            valor["prospeccoes"][0]["probabilidade"].as_f64().unwrap()
                >= valor["prospeccoes"][3]["probabilidade"].as_f64().unwrap()
        );
    }

    #[test]
    fn banco_vazio_gera_resposta_valida() {
        let conexao = Connection::open_in_memory().unwrap();
        conexao
            .execute_batch(
                "CREATE TABLE clientes (id INTEGER PRIMARY KEY, razao_social TEXT, endereco TEXT, contato_responsavel TEXT);
                 CREATE TABLE projetos (id INTEGER PRIMARY KEY, titulo TEXT, descricao TEXT, cliente_id INTEGER, status TEXT, valor REAL);
                 CREATE TABLE projeto_areas (projeto_id INTEGER, area_atuacao_id INTEGER);
                 CREATE TABLE area_atuacoes (id INTEGER PRIMARY KEY, nome TEXT);
                 CREATE TABLE prospeccoes (id INTEGER PRIMARY KEY, cliente_id INTEGER, status TEXT, tags TEXT, noticias TEXT, data_captacao TEXT, observacoes_ml TEXT);
                 CREATE TABLE colaboradores (id INTEGER PRIMARY KEY, nome TEXT, curso TEXT, periodo INTEGER, skills TEXT, areas_interesse TEXT, horas_aacc INTEGER, ativo INTEGER);
                 CREATE TABLE prestador_servicos (colaborador_id INTEGER, projeto_id INTEGER, horas_alocadas INTEGER);",
            )
            .unwrap();
        let valor = gerar_inteligencia(&conexao).unwrap();
        assert_eq!(valor["resumo"]["clientes"], 0);
        assert_eq!(valor["modelo"]["modo"], "priors");
    }
}
