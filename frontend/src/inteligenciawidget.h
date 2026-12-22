#ifndef INTELIGENCIAWIDGET_H
#define INTELIGENCIAWIDGET_H

#include <QWidget>
#include <QTableWidget>
#include <QTextBrowser>
#include <QLabel>
#include <QJsonArray>
#include <QJsonObject>
#include "api_client.h"

class InteligenciaWidget : public QWidget
{
    Q_OBJECT

public:
    explicit InteligenciaWidget(ApiClient *client, QWidget *parent = nullptr);

public slots:
    void refresh();

private slots:
    void onInteligenciaReceived(const QJsonObject &data);
    void onProspeccaoSelecionada();
    void onClienteSelecionado();
    void onProjetoSelecionado();

private:
    void setupUI();
    QWidget* criarKpi(const QString &titulo, const QColor &cor, QLabel **valor, QLabel **detalhe);
    QWidget* criarAbaTabela(QTableWidget **tabela, QTextBrowser **detalhe,
                            const QStringList &cabecalhos);
    void estilizarTabela(QTableWidget *tabela);

    void popularResumo(const QJsonObject &resumo);
    void popularProspeccoes(const QJsonArray &prospeccoes);
    void popularClientes(const QJsonArray &clientes);
    void popularProjetos(const QJsonArray &projetos);
    void popularAlunos(const QJsonArray &alunos);
    void popularPrestacoes(const QJsonObject &prestacoes);

    void mostrarDetalheProspeccao(int linha);
    void mostrarDetalheCliente(int linha);
    void mostrarDetalheProjeto(int linha);

    ApiClient *apiClient;
    QLabel *atualizadoLabel;
    QLabel *modeloLabel;

    // KPIs
    QLabel *prospeccoesLabel;
    QLabel *prospeccoesDetalhe;
    QLabel *probMediaLabel;
    QLabel *probMediaDetalhe;
    QLabel *altaLabel;
    QLabel *altaDetalhe;
    QLabel *clientesLabel;
    QLabel *clientesDetalhe;
    QLabel *alunosLabel;
    QLabel *alunosDetalhe;
    QLabel *horasLabel;
    QLabel *horasDetalhe;
    QLabel *projetosAtivosLabel;
    QLabel *projetosAtivosDetalhe;
    QLabel *modoLabel;
    QLabel *modoDetalhe;

    QTableWidget *prospeccoesTable;
    QTableWidget *clientesTable;
    QTableWidget *projetosTable;
    QTableWidget *alunosTable;
    QTableWidget *cursosTable;
    QTableWidget *areasTable;

    QTextBrowser *prospeccaoDetalhe;
    QTextBrowser *clienteDetalhe;
    QTextBrowser *projetoDetalhe;

    QJsonArray prospeccoesData;
    QJsonArray clientesData;
    QJsonArray projetosData;
};

#endif // INTELIGENCIAWIDGET_H
