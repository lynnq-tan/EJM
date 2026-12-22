#ifndef MAINWINDOW_H
#define MAINWINDOW_H

#include <QMainWindow>
#include <QStackedWidget>
#include <QPushButton>
#include <QLabel>
#include <QVBoxLayout>
#include <QJsonObject>
#include <QVector>
#include "api_client.h"

class DashboardWidget;
class InteligenciaWidget;
class ProjetosWidget;
class ClientesWidget;
class ColaboradoresWidget;
class ProspeccaoWidget;
class ContratosWidget;
class FinanceirosWidget;
class DiretoriaWidget;
class PerfilWidget;

class MainWindow : public QMainWindow
{
    Q_OBJECT

public:
    MainWindow(const QString &token, const QJsonObject &user, QWidget *parent = nullptr);
    ~MainWindow();

private slots:
    void showDashboard();
    void showInteligencia();
    void showProjetos();
    void showClientes();
    void showColaboradores();
    void showProspeccao();
    void showContratos();
    void showFinanceiros();
    void showDiretoria();
    void showPerfil();
    void logout();

private:
    void setupUI();
    void setupSidebar();
    void selectButton(int index);
    void aplicarPermissoes(const QJsonObject &user);

    QStackedWidget *stackedWidget;
    ApiClient *apiClient;

    DashboardWidget *dashboardWidget;
    InteligenciaWidget *inteligenciaWidget;
    ProjetosWidget *projetosWidget;
    ClientesWidget *clientesWidget;
    ColaboradoresWidget *colaboradoresWidget;
    ProspeccaoWidget *prospeccaoWidget;
    ContratosWidget *contratosWidget;
    FinanceirosWidget *financeirosWidget;
    DiretoriaWidget *diretoriaWidget;
    PerfilWidget *perfilWidget;
    QJsonObject usuarioAtual;

    QVector<QPushButton*> sidebarButtons;
    int selectedButtonIndex;
    QLabel *sidebarNome = nullptr;
    QLabel *sidebarCargo = nullptr;
};

#endif // MAINWINDOW_H
