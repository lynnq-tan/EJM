#include "mainwindow.h"
#include "dashboardwidget.h"
#include "inteligenciawidget.h"
#include "projetoswidget.h"
#include "clienteswidget.h"
#include "colaboradoreswidget.h"
#include "prospeccaowidget.h"
#include "contratoswidget.h"
#include "financeiroswidget.h"
#include "diretoriawidget.h"
#include "perfilwidget.h"
#include "permissoes.h"
#include <QStatusBar>
#include <QMessageBox>
#include <QVBoxLayout>
#include <QHBoxLayout>
#include <QPushButton>
#include <QLabel>
#include <QWidget>
#include <QFrame>
#include <QApplication>

static const char *BTN_NORMAL =
    "QPushButton { text-align: left; padding: 9px 12px; margin: 1px 10px; border: none;"
    " border-radius: 8px; background: transparent; color: #CBD5E1; font-size: 12px;"
    " font-weight: 500; }"
    "QPushButton:hover { background: #1E293B; color: #FFFFFF; }";
static const char *BTN_SELECTED =
    "QPushButton { text-align: left; padding: 9px 12px; margin: 1px 10px; border: none;"
    " border-radius: 8px; background: #2563EB; color: #FFFFFF; font-size: 12px;"
    " font-weight: 600; }";

MainWindow::MainWindow(const QString &token, const QJsonObject &user, QWidget *parent)
    : QMainWindow(parent)
    , apiClient(new ApiClient(this))
    , selectedButtonIndex(-1)
{
    apiClient->setAuthToken(token);
    usuarioAtual = user;

    setupUI();
    setupSidebar();
    aplicarPermissoes(user);
    setWindowTitle("EJM — Sistema de Gestão Empresarial");
    resize(1400, 880);
    setMinimumSize(1080, 700);

    statusBar()->showMessage(QString("Pronto — %1 (%2)").arg(user["nome"].toString(), user["cargo"].toString()));

    connect(apiClient, &ApiClient::errorOccurred, this, [this](const QString &erro) {
        QMessageBox::warning(this, "Erro", erro);
    });

    connect(apiClient, &ApiClient::perfilAtualizado, this, [this](const QJsonObject &atualizado) {
        usuarioAtual = atualizado;
        sidebarNome->setText(atualizado["nome"].toString());
        sidebarCargo->setText(atualizado["cargo"].toString());
        statusBar()->showMessage(QString("Pronto — %1 (%2)")
            .arg(atualizado["nome"].toString(), atualizado["cargo"].toString()));
        aplicarPermissoes(atualizado);
    });

    connect(apiClient, &ApiClient::authExpired, this, [this]() {
        QMessageBox::critical(this, "Sessão expirada",
                              "Sua sessão expirou ou o token é inválido. Faça login novamente.");
        close();
    });

    // Carrega clientes desde o início para o formulário de novo projeto.
    apiClient->getClientes();
}

void MainWindow::aplicarPermissoes(const QJsonObject &user)
{
    const QString cargo = user["cargo"].toString();

    projetosWidget->definirPermissaoGerenciar(Permissoes::gerenciarProjetos(cargo));
    colaboradoresWidget->definirPermissaoCadastrar(Permissoes::cadastrarPessoas(cargo));
    contratosWidget->definirPermissaoGerenciar(Permissoes::gerenciarProjetos(cargo));
    financeirosWidget->definirPermissaoGerenciar(Permissoes::gerenciarFinanceiro(cargo));
    diretoriaWidget->definirPermissaoAdministrar(Permissoes::administrar(cargo));
}

MainWindow::~MainWindow() {}

void MainWindow::selectButton(int index)
{
    if (selectedButtonIndex >= 0 && selectedButtonIndex < sidebarButtons.size())
        sidebarButtons[selectedButtonIndex]->setStyleSheet(BTN_NORMAL);
    selectedButtonIndex = index;
    if (index >= 0 && index < sidebarButtons.size())
        sidebarButtons[index]->setStyleSheet(BTN_SELECTED);
}

void MainWindow::setupUI()
{
    QWidget *central = new QWidget;
    central->setObjectName("central");
    central->setStyleSheet("QWidget#central { background: #F1F5F9; }");
    QHBoxLayout *mainLayout = new QHBoxLayout(central);
    mainLayout->setContentsMargins(0, 0, 0, 0);
    mainLayout->setSpacing(0);

    stackedWidget = new QStackedWidget;
    mainLayout->addWidget(stackedWidget, 1);

    setCentralWidget(central);
}

void MainWindow::setupSidebar()
{
    QWidget *sidebar = new QWidget;
    sidebar->setObjectName("sidebar");
    sidebar->setFixedWidth(224);
    sidebar->setStyleSheet(
        "QWidget#sidebar { background: #0F172A; border: none; }"
        "QLabel#sidebarLogo { color: #FFFFFF; font-size: 21px; font-weight: 700; background: transparent; }"
        "QLabel#sidebarSubtitulo { color: #94A3B8; font-size: 9px; background: transparent; }"
        "QLabel#sidebarSecao { color: #64748B; font-size: 9px; font-weight: 700; background: transparent; }"
        "QFrame#sidebarUser { background: #1E293B; border: 1px solid #334155; border-radius: 10px; }"
        "QLabel#sidebarUserName { color: #FFFFFF; font-size: 11px; font-weight: 600; background: transparent; }"
        "QLabel#sidebarUserRole { color: #94A3B8; font-size: 9px; background: transparent; }");

    QVBoxLayout *sidebarLayout = new QVBoxLayout(sidebar);
    sidebarLayout->setContentsMargins(0, 0, 0, 12);
    sidebarLayout->setSpacing(2);

    QVBoxLayout *marca = new QVBoxLayout;
    marca->setContentsMargins(18, 20, 18, 14);
    marca->setSpacing(0);
    QLabel *logo = new QLabel("EJM");
    logo->setObjectName("sidebarLogo");
    marca->addWidget(logo);
    QLabel *subtitulo = new QLabel("Gestão Empresarial");
    subtitulo->setObjectName("sidebarSubtitulo");
    marca->addWidget(subtitulo);
    sidebarLayout->addLayout(marca);

    QLabel *secao = new QLabel("  NAVEGAÇÃO");
    secao->setObjectName("sidebarSecao");
    secao->setContentsMargins(18, 4, 0, 4);
    sidebarLayout->addWidget(secao);

    auto createSidebarButton = [this](const QString &text, void (MainWindow::*slot)()) -> QPushButton* {
        QPushButton *btn = new QPushButton(text);
        btn->setCursor(Qt::PointingHandCursor);
        btn->setStyleSheet(BTN_NORMAL);
        connect(btn, &QPushButton::clicked, this, slot);
        sidebarButtons.append(btn);
        return btn;
    };

    dashboardWidget = new DashboardWidget(apiClient);
    inteligenciaWidget = new InteligenciaWidget(apiClient);
    projetosWidget = new ProjetosWidget(apiClient);
    clientesWidget = new ClientesWidget(apiClient);
    colaboradoresWidget = new ColaboradoresWidget(apiClient);
    prospeccaoWidget = new ProspeccaoWidget(apiClient);
    contratosWidget = new ContratosWidget(apiClient);
    financeirosWidget = new FinanceirosWidget(apiClient);
    diretoriaWidget = new DiretoriaWidget(apiClient);
    perfilWidget = new PerfilWidget(apiClient);
    perfilWidget->setUsuario(usuarioAtual);

    stackedWidget->addWidget(dashboardWidget);
    stackedWidget->addWidget(inteligenciaWidget);
    stackedWidget->addWidget(projetosWidget);
    stackedWidget->addWidget(clientesWidget);
    stackedWidget->addWidget(colaboradoresWidget);
    stackedWidget->addWidget(prospeccaoWidget);
    stackedWidget->addWidget(contratosWidget);
    stackedWidget->addWidget(financeirosWidget);
    stackedWidget->addWidget(diretoriaWidget);
    stackedWidget->addWidget(perfilWidget);

    sidebarLayout->addWidget(createSidebarButton("▦  Painel de Decisão", &MainWindow::showDashboard));
    sidebarLayout->addWidget(createSidebarButton("▤  Projetos", &MainWindow::showProjetos));
    sidebarLayout->addWidget(createSidebarButton("◉  Clientes", &MainWindow::showClientes));
    sidebarLayout->addWidget(createSidebarButton("◍  Colaboradores", &MainWindow::showColaboradores));
    sidebarLayout->addWidget(createSidebarButton("◈  Prospecção", &MainWindow::showProspeccao));
    sidebarLayout->addWidget(createSidebarButton("◆  Inteligência", &MainWindow::showInteligencia));
    sidebarLayout->addWidget(createSidebarButton("▣  Contratos", &MainWindow::showContratos));
    sidebarLayout->addWidget(createSidebarButton("▥  Financeiro", &MainWindow::showFinanceiros));
    sidebarLayout->addWidget(createSidebarButton("◐  Diretoria", &MainWindow::showDiretoria));
    sidebarLayout->addWidget(createSidebarButton("◯  Meu Perfil", &MainWindow::showPerfil));
    sidebarLayout->addStretch();

    QFrame *userCard = new QFrame;
    userCard->setObjectName("sidebarUser");
    userCard->setContentsMargins(0, 0, 0, 0);
    QVBoxLayout *userLayout = new QVBoxLayout(userCard);
    userLayout->setContentsMargins(12, 10, 12, 10);
    userLayout->setSpacing(2);
    sidebarNome = new QLabel(usuarioAtual["nome"].toString());
    sidebarNome->setObjectName("sidebarUserName");
    sidebarNome->setWordWrap(true);
    userLayout->addWidget(sidebarNome);
    sidebarCargo = new QLabel(usuarioAtual["cargo"].toString());
    sidebarCargo->setObjectName("sidebarUserRole");
    userLayout->addWidget(sidebarCargo);
    userLayout->addSpacing(6);

    QPushButton *logoutBtn = new QPushButton("Sair do Sistema");
    logoutBtn->setCursor(Qt::PointingHandCursor);
    logoutBtn->setStyleSheet(
        "QPushButton { background: transparent; color: #FCA5A5; border: 1px solid #7F1D1D;"
        " border-radius: 8px; padding: 7px 8px; font-size: 11px; font-weight: 600; text-align: center; }"
        "QPushButton:hover { background: #7F1D1D; color: #FFFFFF; border-color: #7F1D1D; }");
    connect(logoutBtn, &QPushButton::clicked, this, &MainWindow::logout);
    userLayout->addWidget(logoutBtn);

    QVBoxLayout *rodape = new QVBoxLayout;
    rodape->setContentsMargins(12, 0, 12, 0);
    rodape->addWidget(userCard);
    sidebarLayout->addLayout(rodape);

    QHBoxLayout *centralLayout = qobject_cast<QHBoxLayout *>(centralWidget()->layout());
    centralLayout->insertWidget(0, sidebar);

    showDashboard();
}

void MainWindow::showDashboard() { selectButton(0); stackedWidget->setCurrentIndex(0); dashboardWidget->refresh(); }
void MainWindow::showProjetos() { selectButton(1); stackedWidget->setCurrentIndex(2); projetosWidget->refresh(); }
void MainWindow::showClientes() { selectButton(2); stackedWidget->setCurrentIndex(3); clientesWidget->refresh(); }
void MainWindow::showColaboradores() { selectButton(3); stackedWidget->setCurrentIndex(4); colaboradoresWidget->refresh(); }
void MainWindow::showProspeccao() { selectButton(4); stackedWidget->setCurrentIndex(5); prospeccaoWidget->refresh(); }
void MainWindow::showInteligencia() { selectButton(5); stackedWidget->setCurrentIndex(1); inteligenciaWidget->refresh(); }
void MainWindow::showContratos() { selectButton(6); stackedWidget->setCurrentIndex(6); contratosWidget->refresh(); }
void MainWindow::showFinanceiros() { selectButton(7); stackedWidget->setCurrentIndex(7); financeirosWidget->refresh(); }
void MainWindow::showDiretoria() { selectButton(8); stackedWidget->setCurrentIndex(8); diretoriaWidget->refresh(); }
void MainWindow::showPerfil() { selectButton(9); stackedWidget->setCurrentIndex(9); perfilWidget->refresh(); }

void MainWindow::logout()
{
    apiClient->setAuthToken("");
    close();
}
