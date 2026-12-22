#include "inteligenciawidget.h"
#include "formatutils.h"
#include <QVBoxLayout>
#include <QHBoxLayout>
#include <QGridLayout>
#include <QHeaderView>
#include <QTabWidget>
#include <QSplitter>
#include <QFrame>
#include <QPushButton>
#include <QJsonArray>
#include <QJsonObject>
#include <QDateTime>
#include <QColor>

namespace {

const QColor COR_AZUL("#2563EB");
const QColor COR_VERDE("#10B981");
const QColor COR_VERMELHO("#EF4444");
const QColor COR_LARANJA("#F59E0B");
const QColor COR_ROXO("#8B5CF6");
const QColor COR_CIANO("#06B6D4");
const QColor COR_ROSA("#EC4899");
const QColor COR_SLATE("#64748B");

QString nivelTexto(const QString &nivel)
{
    if (nivel == "alta") return "Alta";
    if (nivel == "media") return "Média";
    if (nivel == "baixa") return "Baixa";
    return formatSnakeCase(nivel);
}

QString nivelCor(const QString &nivel)
{
    if (nivel == "alta") return COR_VERDE.name();
    if (nivel == "media") return COR_LARANJA.name();
    return COR_VERMELHO.name();
}

QString percentual(double valor)
{
    return QString("%1%").arg(valor, 0, 'f', 1).replace('.', ',');
}

QString listaAreas(const QJsonArray &areas)
{
    QStringList nomes;
    for (const auto &area : areas)
        nomes << area.toString();
    return nomes.isEmpty() ? "—" : nomes.join(", ");
}

QString nomesAlunos(const QJsonArray &alunos)
{
    QStringList nomes;
    for (const auto &item : alunos) {
        const QJsonObject aluno = item.toObject();
        nomes << QString("%1 (%2%)").arg(aluno["nome"].toString())
                     .arg(aluno["aderencia"].toDouble(), 0, 'f', 0);
        if (nomes.size() >= 3)
            break;
    }
    return nomes.isEmpty() ? "—" : nomes.join(", ");
}

QString htmlAlunosRecomendados(const QJsonArray &alunos)
{
    if (alunos.isEmpty())
        return "<p style='color:#94A3B8'>Nenhum aluno disponível com horas livres para recomendar.</p>";

    QString html = "<table width='100%' cellspacing='0' cellpadding='4'>";
    html += "<tr style='color:#64748B'><td><b>Aluno</b></td><td><b>Curso</b></td>"
            "<td><b>Aderência</b></td><td><b>Horas livres</b></td></tr>";
    for (const auto &item : alunos) {
        const QJsonObject aluno = item.toObject();
        html += QString(
                    "<tr><td><b>%1</b><br/><span style='color:#64748B;font-size:10px'>%2</span></td>"
                    "<td>%3<br/><span style='color:#64748B'>%4º período</span></td>"
                    "<td style='color:%5'><b>%6%</b></td><td>%7 h</td></tr>")
                    .arg(aluno["nome"].toString().toHtmlEscaped(),
                         aluno["justificativa"].toString().toHtmlEscaped(),
                         aluno["curso"].toString().toHtmlEscaped(),
                         QString::number(aluno["periodo"].toInt()),
                         nivelCor(aluno["aderencia"].toDouble() >= 65 ? "alta"
                                 : aluno["aderencia"].toDouble() >= 40 ? "media" : "baixa"),
                         QString::number(aluno["aderencia"].toDouble(), 'f', 1).replace('.', ','),
                         QString::number(aluno["horas_disponiveis"].toInt()));
    }
    html += "</table>";
    return html;
}

QString htmlFatores(const QJsonArray &fatores)
{
    if (fatores.isEmpty())
        return QString();

    QString html = "<h4 style='color:#0F172A;margin-bottom:2px'>Fatores do modelo</h4>";
    html += "<table width='100%' cellspacing='0' cellpadding='3'>";
    html += "<tr style='color:#64748B'><td><b>Fator</b></td><td><b>Valor</b></td>"
            "<td><b>Impacto</b></td><td><b>Descrição</b></td></tr>";
    for (const auto &item : fatores) {
        const QJsonObject fator = item.toObject();
        html += QString("<tr><td>%1</td><td>%2</td><td><b>%3</b></td>"
                        "<td style='color:#64748B'>%4</td></tr>")
                    .arg(fator["nome"].toString().toHtmlEscaped(),
                         QString::number(fator["valor"].toDouble(), 'f', 2).replace('.', ','),
                         QString::number(fator["impacto"].toDouble(), 'f', 2).replace('.', ','),
                         fator["descricao"].toString().toHtmlEscaped());
    }
    html += "</table>";
    return html;
}

QString htmlDetalheProspeccao(const QJsonObject &p)
{
    const double prob = p["probabilidade"].toDouble();
    const QString nivel = p["nivel"].toString();
    QString html;
    html += QString("<h3 style='margin:0'>%1 <span style='color:%2'>· %3% (%4)</span></h3>")
                .arg(p["cliente"].toString().toHtmlEscaped(), nivelCor(nivel),
                     percentual(prob), nivelTexto(nivel));
    html += QString("<p><b>Status:</b> %1 &nbsp;·&nbsp; <b>Áreas:</b> %2</p>")
                .arg(formatSnakeCase(p["status"].toString()), listaAreas(p["areas"].toArray()).toHtmlEscaped());
    if (!p["tags"].toString().isEmpty())
        html += QString("<p><b>Tags:</b> %1</p>").arg(p["tags"].toString().toHtmlEscaped());
    if (!p["noticias"].toString().isEmpty()) {
        QString noticias = p["noticias"].toString().toHtmlEscaped();
        noticias.replace("\n", "<br/>");
        html += QString("<p><b>Notícias:</b> %1</p>").arg(noticias);
    }
    html += htmlFatores(p["fatores"].toArray());
    html += "<h4 style='color:#0F172A;margin-bottom:2px'>Alunos recomendados</h4>";
    html += htmlAlunosRecomendados(p["alunos_recomendados"].toArray());
    return html;
}

QString htmlDetalheCliente(const QJsonObject &c)
{
    const double potencial = c["potencial"].toDouble();
    const QString nivel = c["nivel"].toString();
    QString html;
    html += QString("<h3 style='margin:0'>%1 <span style='color:%2'>· potencial %3% (%4)</span></h3>")
                .arg(c["nome"].toString().toHtmlEscaped(), nivelCor(nivel),
                     percentual(potencial), nivelTexto(nivel));
    html += QString("<p><b>Áreas:</b> %1 &nbsp;·&nbsp; <b>Projetos:</b> %2 (%3 ativos) "
                    "&nbsp;·&nbsp; <b>Valor histórico:</b> %4</p>")
                .arg(listaAreas(c["areas"].toArray()).toHtmlEscaped(),
                     QString::number(c["projetos"].toInt()),
                     QString::number(c["projetos_ativos"].toInt()),
                     formatarMoeda(c["valor_total"].toDouble()));
    html += QString("<p><b>Prospecções:</b> %1 &nbsp;·&nbsp; <b>Convertidas:</b> %2</p>")
                .arg(QString::number(c["prospeccoes"].toInt()),
                     QString::number(c["convertidas"].toInt()));
    html += "<h4 style='color:#0F172A;margin-bottom:2px'>Alunos recomendados para o perfil</h4>";
    html += htmlAlunosRecomendados(c["alunos_recomendados"].toArray());
    return html;
}

QString htmlDetalheProjeto(const QJsonObject &p)
{
    QString html;
    html += QString("<h3 style='margin:0'>%1 <span style='color:#64748B'>· %2</span></h3>")
                .arg(p["titulo"].toString().toHtmlEscaped(), p["cliente"].toString().toHtmlEscaped());
    html += QString("<p><b>Status:</b> %1 &nbsp;·&nbsp; <b>Valor:</b> %2 "
                    "&nbsp;·&nbsp; <b>Horas alocadas:</b> %3 h &nbsp;·&nbsp; <b>Áreas:</b> %4</p>")
                .arg(formatSnakeCase(p["status"].toString()),
                     formatarMoeda(p["valor"].toDouble()),
                     QString::number(p["horas_alocadas"].toInt()),
                     listaAreas(p["areas"].toArray()).toHtmlEscaped());

    const QJsonArray alocados = p["alunos_alocados"].toArray();
    html += "<h4 style='color:#0F172A;margin-bottom:2px'>Alunos já alocados</h4>";
    if (alocados.isEmpty()) {
        html += "<p style='color:#94A3B8'>Nenhum aluno alocado neste projeto.</p>";
    } else {
        QStringList itens;
        for (const auto &item : alocados) {
            const QJsonObject a = item.toObject();
            itens << QString("%1 (%2, %3 h)").arg(a["nome"].toString().toHtmlEscaped(),
                                                  a["curso"].toString().toHtmlEscaped(),
                                                  QString::number(a["horas"].toInt()));
        }
        html += QString("<p>%1</p>").arg(itens.join(" · "));
    }
    html += "<h4 style='color:#0F172A;margin-bottom:2px'>Alunos recomendados (não alocados)</h4>";
    html += htmlAlunosRecomendados(p["alunos_recomendados"].toArray());
    return html;
}

} // namespace

InteligenciaWidget::InteligenciaWidget(ApiClient *client, QWidget *parent)
    : QWidget(parent)
    , apiClient(client)
{
    setupUI();
    connect(apiClient, &ApiClient::inteligenciaReceived, this, &InteligenciaWidget::onInteligenciaReceived);
}

void InteligenciaWidget::refresh()
{
    atualizadoLabel->setText("Calculando inferência...");
    apiClient->getInteligencia();
}

void InteligenciaWidget::setupUI()
{
    QVBoxLayout *mainLayout = new QVBoxLayout(this);
    mainLayout->setContentsMargins(18, 14, 18, 14);
    mainLayout->setSpacing(8);

    QHBoxLayout *cabecalho = new QHBoxLayout;
    QVBoxLayout *titulos = new QVBoxLayout;
    titulos->setSpacing(0);
    QLabel *title = new QLabel("Inteligência de Clientes e Equipe");
    title->setStyleSheet("font-size: 20px; font-weight: 700; color: #0F172A;");
    titulos->addWidget(title);
    QLabel *subtitulo = new QLabel("Deep learning para propensão de conversão e potencial dos clientes, "
                                   "com cruzamento dos perfis de alunos disponíveis.");
    subtitulo->setStyleSheet("font-size: 11px; color: #64748B;");
    titulos->addWidget(subtitulo);
    cabecalho->addLayout(titulos, 1);

    QPushButton *recalcularBtn = new QPushButton("Recalcular");
    recalcularBtn->setCursor(Qt::PointingHandCursor);
    connect(recalcularBtn, &QPushButton::clicked, this, &InteligenciaWidget::refresh);
    cabecalho->addWidget(recalcularBtn, 0, Qt::AlignTop);
    mainLayout->addLayout(cabecalho);

    atualizadoLabel = new QLabel("Aguardando dados...");
    atualizadoLabel->setStyleSheet("font-size: 10px; color: #94A3B8;");
    mainLayout->addWidget(atualizadoLabel);

    QGridLayout *kpisLayout = new QGridLayout;
    kpisLayout->setSpacing(10);
    kpisLayout->addWidget(criarKpi("Prospecções analisadas", COR_AZUL, &prospeccoesLabel, &prospeccoesDetalhe), 0, 0);
    kpisLayout->addWidget(criarKpi("Probabilidade média", COR_ROXO, &probMediaLabel, &probMediaDetalhe), 0, 1);
    kpisLayout->addWidget(criarKpi("Alta propensão", COR_VERDE, &altaLabel, &altaDetalhe), 0, 2);
    kpisLayout->addWidget(criarKpi("Clientes", COR_CIANO, &clientesLabel, &clientesDetalhe), 0, 3);
    kpisLayout->addWidget(criarKpi("Alunos disponíveis", COR_ROSA, &alunosLabel, &alunosDetalhe), 1, 0);
    kpisLayout->addWidget(criarKpi("Horas disponíveis", COR_LARANJA, &horasLabel, &horasDetalhe), 1, 1);
    kpisLayout->addWidget(criarKpi("Projetos ativos", COR_VERDE, &projetosAtivosLabel, &projetosAtivosDetalhe), 1, 2);
    kpisLayout->addWidget(criarKpi("Modelo", COR_SLATE, &modoLabel, &modoDetalhe), 1, 3);
    mainLayout->addLayout(kpisLayout);

    modeloLabel = new QLabel;
    modeloLabel->setWordWrap(true);
    modeloLabel->setStyleSheet("background: #FFFFFF; border: 1px solid #E2E8F0; border-radius: 10px;"
                               "padding: 8px 12px; font-size: 10px; color: #475569;");
    mainLayout->addWidget(modeloLabel);

    QTabWidget *tabs = new QTabWidget;
    tabs->setStyleSheet("QTabWidget::pane { border: 1px solid #E2E8F0; border-radius: 8px; background: #FFFFFF; }"
                        "QTabBar::tab { padding: 7px 14px; font-size: 11px; font-weight: 600;"
                        " color: #64748B; background: transparent; border: none; }"
                        "QTabBar::tab:selected { color: #2563EB; border-bottom: 2px solid #2563EB; }");

    // Aba 1: Prospecções
    QWidget *abaProspeccoes = criarAbaTabela(
        &prospeccoesTable, &prospeccaoDetalhe,
        { "Cliente", "Status", "Probabilidade", "Nível", "Áreas", "Alunos recomendados" });
    tabs->addTab(abaProspeccoes, "Prospecções");
    connect(prospeccoesTable, &QTableWidget::itemSelectionChanged,
            this, &InteligenciaWidget::onProspeccaoSelecionada);

    // Aba 2: Clientes
    QWidget *abaClientes = criarAbaTabela(
        &clientesTable, &clienteDetalhe,
        { "Cliente", "Potencial", "Nível", "Áreas", "Projetos", "Valor total", "Alunos recomendados" });
    tabs->addTab(abaClientes, "Clientes");
    connect(clientesTable, &QTableWidget::itemSelectionChanged,
            this, &InteligenciaWidget::onClienteSelecionado);

    // Aba 3: Projetos / prestações
    QWidget *abaProjetos = criarAbaTabela(
        &projetosTable, &projetoDetalhe,
        { "Projeto", "Cliente", "Status", "Valor", "Horas alocadas", "Áreas", "Alunos recomendados" });
    tabs->addTab(abaProjetos, "Projetos e prestações");
    connect(projetosTable, &QTableWidget::itemSelectionChanged,
            this, &InteligenciaWidget::onProjetoSelecionado);

    // Aba 4: Alunos disponíveis
    alunosTable = new QTableWidget;
    estilizarTabela(alunosTable);
    alunosTable->setColumnCount(6);
    alunosTable->setHorizontalHeaderLabels({ "Aluno", "Curso", "Período", "Horas disponíveis", "Projetos", "Áreas de atuação" });
    tabs->addTab(alunosTable, "Alunos disponíveis");

    // Aba 5: Resumo das prestações por área e curso
    QWidget *abaPrestacoes = new QWidget;
    QHBoxLayout *prestLayout = new QHBoxLayout(abaPrestacoes);
    prestLayout->setContentsMargins(8, 8, 8, 8);
    prestLayout->setSpacing(12);

    QVBoxLayout *colCursos = new QVBoxLayout;
    QLabel *tituloCursos = new QLabel("Horas alocadas por curso");
    tituloCursos->setStyleSheet("font-size: 12px; font-weight: 700; color: #0F172A;");
    colCursos->addWidget(tituloCursos);
    cursosTable = new QTableWidget;
    estilizarTabela(cursosTable);
    cursosTable->setColumnCount(2);
    cursosTable->setHorizontalHeaderLabels({ "Curso", "Horas" });
    colCursos->addWidget(cursosTable);
    prestLayout->addLayout(colCursos, 1);

    QVBoxLayout *colAreas = new QVBoxLayout;
    QLabel *tituloAreas = new QLabel("Prestações por área de atuação");
    tituloAreas->setStyleSheet("font-size: 12px; font-weight: 700; color: #0F172A;");
    colAreas->addWidget(tituloAreas);
    areasTable = new QTableWidget;
    estilizarTabela(areasTable);
    areasTable->setColumnCount(4);
    areasTable->setHorizontalHeaderLabels({ "Área", "Projetos", "Horas", "Alunos" });
    colAreas->addWidget(areasTable);
    prestLayout->addLayout(colAreas, 1);

    tabs->addTab(abaPrestacoes, "Prestações por área e curso");
    mainLayout->addWidget(tabs, 1);
}

QWidget* InteligenciaWidget::criarKpi(const QString &titulo, const QColor &cor,
                                      QLabel **valor, QLabel **detalhe)
{
    QFrame *card = new QFrame;
    card->setObjectName("kpiCard");
    card->setStyleSheet(
        "QFrame#kpiCard { background: #FFFFFF; border: 1px solid #E2E8F0; border-radius: 12px; }"
        "QFrame#kpiCard QLabel { border: none; background: transparent; }");

    QHBoxLayout *layout = new QHBoxLayout(card);
    layout->setContentsMargins(12, 10, 12, 10);
    layout->setSpacing(10);

    QFrame *faixa = new QFrame;
    faixa->setFixedWidth(4);
    faixa->setStyleSheet(QString("background: %1; border: none; border-radius: 2px;").arg(cor.name()));
    layout->addWidget(faixa);

    QVBoxLayout *textos = new QVBoxLayout;
    textos->setSpacing(1);

    QLabel *tituloLabel = new QLabel(titulo.toUpper());
    tituloLabel->setStyleSheet("font-size: 8px; font-weight: 600; color: #64748B; letter-spacing: 0.5px;");
    textos->addWidget(tituloLabel);

    *valor = new QLabel("--");
    (*valor)->setStyleSheet("font-size: 18px; font-weight: 700; color: #0F172A;");
    textos->addWidget(*valor);

    *detalhe = new QLabel(QString());
    (*detalhe)->setStyleSheet("font-size: 9px; color: #94A3B8;");
    textos->addWidget(*detalhe);

    layout->addLayout(textos, 1);
    return card;
}

void InteligenciaWidget::estilizarTabela(QTableWidget *tabela)
{
    tabela->horizontalHeader()->setStretchLastSection(true);
    tabela->setSelectionBehavior(QAbstractItemView::SelectRows);
    tabela->setSelectionMode(QAbstractItemView::SingleSelection);
    tabela->setEditTriggers(QAbstractItemView::NoEditTriggers);
    tabela->setAlternatingRowColors(true);
    tabela->verticalHeader()->setVisible(false);
}

QWidget* InteligenciaWidget::criarAbaTabela(QTableWidget **tabela, QTextBrowser **detalhe,
                                            const QStringList &cabecalhos)
{
    QWidget *aba = new QWidget;
    QVBoxLayout *layout = new QVBoxLayout(aba);
    layout->setContentsMargins(0, 0, 0, 0);

    QSplitter *splitter = new QSplitter(Qt::Vertical);
    splitter->setChildrenCollapsible(false);

    *tabela = new QTableWidget;
    estilizarTabela(*tabela);
    (*tabela)->setColumnCount(cabecalhos.size());
    (*tabela)->setHorizontalHeaderLabels(cabecalhos);
    splitter->addWidget(*tabela);

    *detalhe = new QTextBrowser;
    (*detalhe)->setOpenExternalLinks(false);
    (*detalhe)->setStyleSheet("QTextBrowser { background: #FFFFFF; border: none; padding: 6px; }");
    (*detalhe)->setMinimumHeight(160);
    splitter->addWidget(*detalhe);
    splitter->setStretchFactor(0, 3);
    splitter->setStretchFactor(1, 1);

    layout->addWidget(splitter);
    return aba;
}

void InteligenciaWidget::onInteligenciaReceived(const QJsonObject &data)
{
    const QJsonObject modelo = data["modelo"].toObject();
    const QJsonObject resumo = data["resumo"].toObject();
    const QJsonArray prospeccoes = data["prospeccoes"].toArray();
    const QJsonArray clientes = data["clientes"].toArray();
    const QJsonArray projetos = data["projetos"].toArray();

    popularResumo(resumo);

    const QString modo = modelo["modo"].toString();
    const int amostras = modelo["amostras_treino"].toInt();
    const double acuracia = modelo["acuracia_treino"].toDouble();

    modoLabel->setText(modo == "treinado" ? "Treinado" : "Priors");
    modoDetalhe->setText(modo == "treinado"
        ? QString("%1 amostras · acurácia %2%").arg(amostras).arg(percentual(acuracia))
        : QString("%1 amostras rotuladas (mín. 4)").arg(amostras));

    QString features;
    for (const auto &f : modelo["features"].toArray())
        features += (features.isEmpty() ? "" : " · ") + f.toString();

    modeloLabel->setText(QString("<b>Modelo:</b> %1 &nbsp;|&nbsp; <b>Modo:</b> %2 "
                                 "&nbsp;|&nbsp; <b>Features:</b> %3")
                             .arg(modelo["tipo"].toString().toHtmlEscaped(),
                                  modo == "treinado" ? "treinado com dados do banco" : "priors heurísticos (poucos rótulos convertido/perdido)",
                                  features.toHtmlEscaped()));

    atualizadoLabel->setText("Atualizado em " + QDateTime::currentDateTime().toString("dd/MM/yyyy HH:mm:ss"));

    prospeccoesData = prospeccoes;
    clientesData = clientes;
    projetosData = projetos;

    popularProspeccoes(prospeccoes);
    popularClientes(clientes);
    popularProjetos(projetos);
    popularAlunos(data["alunos"].toArray());
    popularPrestacoes(data["prestacoes"].toObject());
}

void InteligenciaWidget::popularResumo(const QJsonObject &resumo)
{
    const int prospeccoes = resumo["prospeccoes"].toInt();
    const double probMedia = resumo["probabilidade_media"].toDouble();
    const int alta = resumo["alta_propensao"].toInt();

    prospeccoesLabel->setText(QString::number(prospeccoes));
    prospeccoesDetalhe->setText("com perfil inferido");
    probMediaLabel->setText(percentual(probMedia));
    probMediaDetalhe->setText("média das prospecções");
    altaLabel->setText(QString::number(alta));
    altaDetalhe->setText(alta == 1 ? "acima de 65%" : "acima de 65%");
    clientesLabel->setText(QString::number(resumo["clientes"].toInt()));
    clientesDetalhe->setText("com potencial calculado");
    alunosLabel->setText(QString("%1 / %2").arg(resumo["alunos_disponiveis"].toInt())
                             .arg(resumo["alunos_ativos"].toInt()));
    alunosDetalhe->setText("disponíveis / ativos");
    horasLabel->setText(QString("%1 h").arg(resumo["horas_disponiveis"].toInt()));
    horasDetalhe->setText("livres até 480 h por aluno");
    projetosAtivosLabel->setText(QString::number(resumo["projetos_ativos"].toInt()));
    projetosAtivosDetalhe->setText("pendentes, aprovados ou em andamento");
}

void InteligenciaWidget::popularProspeccoes(const QJsonArray &prospeccoes)
{
    prospeccoesTable->setRowCount(prospeccoes.size());
    for (int i = 0; i < prospeccoes.size(); i++) {
        const QJsonObject p = prospeccoes[i].toObject();
        const double prob = p["probabilidade"].toDouble();
        const QString nivel = p["nivel"].toString();

        prospeccoesTable->setItem(i, 0, new QTableWidgetItem(p["cliente"].toString()));
        prospeccoesTable->setItem(i, 1, new QTableWidgetItem(formatSnakeCase(p["status"].toString())));

        auto *itemProb = new QTableWidgetItem(percentual(prob));
        itemProb->setForeground(QColor(nivelCor(nivel)));
        prospeccoesTable->setItem(i, 2, itemProb);

        auto *itemNivel = new QTableWidgetItem(nivelTexto(nivel));
        itemNivel->setForeground(QColor(nivelCor(nivel)));
        prospeccoesTable->setItem(i, 3, itemNivel);

        prospeccoesTable->setItem(i, 4, new QTableWidgetItem(listaAreas(p["areas"].toArray())));
        prospeccoesTable->setItem(i, 5, new QTableWidgetItem(nomesAlunos(p["alunos_recomendados"].toArray())));
    }
    prospeccoesTable->resizeColumnsToContents();

    if (prospeccoes.isEmpty()) {
        prospeccaoDetalhe->setHtml("<p style='color:#94A3B8'>Nenhuma prospecção cadastrada.</p>");
    } else {
        prospeccoesTable->selectRow(0);
        mostrarDetalheProspeccao(0);
    }
}

void InteligenciaWidget::popularClientes(const QJsonArray &clientes)
{
    clientesTable->setRowCount(clientes.size());
    for (int i = 0; i < clientes.size(); i++) {
        const QJsonObject c = clientes[i].toObject();
        const double potencial = c["potencial"].toDouble();
        const QString nivel = c["nivel"].toString();

        clientesTable->setItem(i, 0, new QTableWidgetItem(c["nome"].toString()));

        auto *itemPot = new QTableWidgetItem(percentual(potencial));
        itemPot->setForeground(QColor(nivelCor(nivel)));
        clientesTable->setItem(i, 1, itemPot);

        auto *itemNivel = new QTableWidgetItem(nivelTexto(nivel));
        itemNivel->setForeground(QColor(nivelCor(nivel)));
        clientesTable->setItem(i, 2, itemNivel);

        clientesTable->setItem(i, 3, new QTableWidgetItem(listaAreas(c["areas"].toArray())));
        clientesTable->setItem(i, 4, new QTableWidgetItem(
            QString("%1 (%2 ativos)").arg(c["projetos"].toInt()).arg(c["projetos_ativos"].toInt())));
        clientesTable->setItem(i, 5, new QTableWidgetItem(formatarMoeda(c["valor_total"].toDouble())));
        clientesTable->setItem(i, 6, new QTableWidgetItem(nomesAlunos(c["alunos_recomendados"].toArray())));
    }
    clientesTable->resizeColumnsToContents();

    if (clientes.isEmpty()) {
        clienteDetalhe->setHtml("<p style='color:#94A3B8'>Nenhum cliente cadastrado.</p>");
    } else {
        clientesTable->selectRow(0);
        mostrarDetalheCliente(0);
    }
}

void InteligenciaWidget::popularProjetos(const QJsonArray &projetos)
{
    projetosTable->setRowCount(projetos.size());
    for (int i = 0; i < projetos.size(); i++) {
        const QJsonObject p = projetos[i].toObject();
        projetosTable->setItem(i, 0, new QTableWidgetItem(p["titulo"].toString()));
        projetosTable->setItem(i, 1, new QTableWidgetItem(p["cliente"].toString()));
        projetosTable->setItem(i, 2, new QTableWidgetItem(formatSnakeCase(p["status"].toString())));
        projetosTable->setItem(i, 3, new QTableWidgetItem(formatarMoeda(p["valor"].toDouble())));
        projetosTable->setItem(i, 4, new QTableWidgetItem(QString("%1 h").arg(p["horas_alocadas"].toInt())));
        projetosTable->setItem(i, 5, new QTableWidgetItem(listaAreas(p["areas"].toArray())));
        projetosTable->setItem(i, 6, new QTableWidgetItem(nomesAlunos(p["alunos_recomendados"].toArray())));
    }
    projetosTable->resizeColumnsToContents();

    if (projetos.isEmpty()) {
        projetoDetalhe->setHtml("<p style='color:#94A3B8'>Nenhum projeto cadastrado.</p>");
    } else {
        projetosTable->selectRow(0);
        mostrarDetalheProjeto(0);
    }
}

void InteligenciaWidget::popularAlunos(const QJsonArray &alunos)
{
    alunosTable->setRowCount(alunos.size());
    for (int i = 0; i < alunos.size(); i++) {
        const QJsonObject a = alunos[i].toObject();
        alunosTable->setItem(i, 0, new QTableWidgetItem(a["nome"].toString()));
        alunosTable->setItem(i, 1, new QTableWidgetItem(a["curso"].toString()));
        alunosTable->setItem(i, 2, new QTableWidgetItem(QString("%1º").arg(a["periodo"].toInt())));
        alunosTable->setItem(i, 3, new QTableWidgetItem(QString("%1 h").arg(a["horas_disponiveis"].toInt())));
        alunosTable->setItem(i, 4, new QTableWidgetItem(QString::number(a["projetos_count"].toInt())));
        alunosTable->setItem(i, 5, new QTableWidgetItem(listaAreas(a["areas"].toArray())));
    }
    alunosTable->resizeColumnsToContents();
}

void InteligenciaWidget::popularPrestacoes(const QJsonObject &prestacoes)
{
    const QJsonArray cursos = prestacoes["horas_por_curso"].toArray();
    cursosTable->setRowCount(cursos.size());
    for (int i = 0; i < cursos.size(); i++) {
        const QJsonObject c = cursos[i].toObject();
        cursosTable->setItem(i, 0, new QTableWidgetItem(c["curso"].toString()));
        cursosTable->setItem(i, 1, new QTableWidgetItem(QString("%1 h").arg(c["horas"].toInt())));
    }
    cursosTable->resizeColumnsToContents();

    const QJsonArray areas = prestacoes["por_area"].toArray();
    areasTable->setRowCount(areas.size());
    for (int i = 0; i < areas.size(); i++) {
        const QJsonObject a = areas[i].toObject();
        areasTable->setItem(i, 0, new QTableWidgetItem(a["area"].toString()));
        areasTable->setItem(i, 1, new QTableWidgetItem(QString::number(a["projetos"].toInt())));
        areasTable->setItem(i, 2, new QTableWidgetItem(QString("%1 h").arg(a["horas"].toInt())));
        areasTable->setItem(i, 3, new QTableWidgetItem(QString::number(a["alunos"].toInt())));
    }
    areasTable->resizeColumnsToContents();
}

void InteligenciaWidget::onProspeccaoSelecionada()
{
    mostrarDetalheProspeccao(prospeccoesTable->currentRow());
}

void InteligenciaWidget::onClienteSelecionado()
{
    mostrarDetalheCliente(clientesTable->currentRow());
}

void InteligenciaWidget::onProjetoSelecionado()
{
    mostrarDetalheProjeto(projetosTable->currentRow());
}

void InteligenciaWidget::mostrarDetalheProspeccao(int linha)
{
    if (linha < 0 || linha >= prospeccoesData.size())
        return;
    prospeccaoDetalhe->setHtml(htmlDetalheProspeccao(prospeccoesData[linha].toObject()));
}

void InteligenciaWidget::mostrarDetalheCliente(int linha)
{
    if (linha < 0 || linha >= clientesData.size())
        return;
    clienteDetalhe->setHtml(htmlDetalheCliente(clientesData[linha].toObject()));
}

void InteligenciaWidget::mostrarDetalheProjeto(int linha)
{
    if (linha < 0 || linha >= projetosData.size())
        return;
    projetoDetalhe->setHtml(htmlDetalheProjeto(projetosData[linha].toObject()));
}
