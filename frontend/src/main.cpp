#include <QApplication>
#include <QFont>
#include <QPalette>
#include <QStyleFactory>
#include <QDir>
#include <QJsonDocument>
#include <QPushButton>
#include <QTimer>
#include <functional>
#include "mainwindow.h"
#include "loginwindow.h"

static const char *ESTILO_GLOBAL = R"QSS(
QWidget {
    font-family: "DejaVu Sans";
    font-size: 12px;
    color: #0F172A;
}
QMainWindow, QDialog {
    background: #F1F5F9;
}
QStackedWidget {
    background: #F1F5F9;
}
QLabel {
    background: transparent;
    border: none;
}
QPushButton {
    background: #FFFFFF;
    color: #0F172A;
    border: 1px solid #CBD5E1;
    border-radius: 6px;
    padding: 6px 12px;
    font-weight: 500;
}
QPushButton:hover {
    background: #F8FAFC;
    border-color: #94A3B8;
}
QPushButton:pressed {
    background: #E2E8F0;
}
QPushButton:disabled {
    background: #F8FAFC;
    color: #94A3B8;
    border-color: #E2E8F0;
}
QLineEdit, QComboBox, QSpinBox, QDoubleSpinBox, QDateEdit, QTextEdit, QPlainTextEdit {
    background: #FFFFFF;
    color: #0F172A;
    border: 1px solid #CBD5E1;
    border-radius: 6px;
    padding: 5px 8px;
    selection-background-color: #BFDBFE;
    selection-color: #0F172A;
}
QLineEdit:focus, QComboBox:focus, QSpinBox:focus, QDoubleSpinBox:focus,
QDateEdit:focus, QTextEdit:focus, QPlainTextEdit:focus {
    border: 1px solid #2563EB;
}
QLineEdit:disabled, QComboBox:disabled, QSpinBox:disabled, QDoubleSpinBox:disabled,
QDateEdit:disabled {
    background: #F8FAFC;
    color: #94A3B8;
}
QComboBox QAbstractItemView {
    background: #FFFFFF;
    border: 1px solid #E2E8F0;
    selection-background-color: #DBEAFE;
    selection-color: #0F172A;
    outline: 0;
}
QTableWidget, QTableView {
    background: #FFFFFF;
    alternate-background-color: #F8FAFC;
    border: 1px solid #E2E8F0;
    border-radius: 8px;
    gridline-color: #F1F5F9;
    selection-background-color: #DBEAFE;
    selection-color: #0F172A;
    outline: 0;
}
QTableWidget::item, QTableView::item {
    padding: 5px 8px;
}
QHeaderView::section {
    background: #F8FAFC;
    color: #475569;
    border: none;
    border-bottom: 1px solid #E2E8F0;
    padding: 7px 8px;
    font-weight: 600;
    font-size: 11px;
}
QTableCornerButton::section {
    background: #F8FAFC;
    border: none;
    border-bottom: 1px solid #E2E8F0;
}
QGroupBox {
    background: #FFFFFF;
    border: 1px solid #E2E8F0;
    border-radius: 10px;
    margin-top: 14px;
    padding: 12px 10px 10px 10px;
    font-weight: 600;
    color: #0F172A;
}
QGroupBox::title {
    subcontrol-origin: margin;
    subcontrol-position: top left;
    left: 12px;
    padding: 0 6px;
    color: #334155;
    background: transparent;
}
QScrollArea {
    border: none;
    background: transparent;
}
QScrollBar:vertical {
    background: transparent;
    width: 10px;
    margin: 2px;
}
QScrollBar::handle:vertical {
    background: #CBD5E1;
    border-radius: 4px;
    min-height: 32px;
}
QScrollBar::handle:vertical:hover {
    background: #94A3B8;
}
QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {
    height: 0;
}
QScrollBar::add-page:vertical, QScrollBar::sub-page:vertical {
    background: transparent;
}
QScrollBar:horizontal {
    background: transparent;
    height: 10px;
    margin: 2px;
}
QScrollBar::handle:horizontal {
    background: #CBD5E1;
    border-radius: 4px;
    min-width: 32px;
}
QScrollBar::handle:horizontal:hover {
    background: #94A3B8;
}
QScrollBar::add-line:horizontal, QScrollBar::sub-line:horizontal {
    width: 0;
}
QScrollBar::add-page:horizontal, QScrollBar::sub-page:horizontal {
    background: transparent;
}
QStatusBar {
    background: #FFFFFF;
    border-top: 1px solid #E2E8F0;
    color: #64748B;
    font-size: 11px;
}
QMenuBar {
    background: #FFFFFF;
    border-bottom: 1px solid #E2E8F0;
}
QMenuBar::item {
    padding: 6px 12px;
    background: transparent;
}
QMenuBar::item:selected {
    background: #EFF6FF;
}
QMenu {
    background: #FFFFFF;
    border: 1px solid #E2E8F0;
    padding: 4px;
}
QMenu::item {
    padding: 6px 20px 6px 12px;
    border-radius: 4px;
}
QMenu::item:selected {
    background: #EFF6FF;
    color: #1D4ED8;
}
QToolTip {
    background: #0F172A;
    color: #FFFFFF;
    border: none;
    padding: 5px 8px;
    font-size: 11px;
}
QMessageBox {
    background: #FFFFFF;
}
QMessageBox QLabel {
    color: #0F172A;
    font-size: 12px;
}
QCheckBox {
    color: #334155;
    spacing: 6px;
}
QDialogButtonBox QPushButton {
    min-width: 84px;
}
)QSS";


static int executarCapturas(QApplication &app, const QString &diretorio,
                            const QString &token, const QJsonObject &usuario)
{
    QDir().mkpath(diretorio);

    auto *login = new LoginWindow;
    login->show();

    QTimer::singleShot(900, &app, [&app, diretorio, token, usuario, login]() {
        login->grab().save(QDir(diretorio).filePath("00-login.png"));
        login->close();
        login->deleteLater();

        auto *janela = new MainWindow(token, usuario);
        janela->resize(1400, 880);
        janela->show();

        const QVector<QPair<QString, QString>> paginas = {
            {"01-painel.png", "Painel de Decisão"},
            {"02-projetos.png", "Projetos"},
            {"03-clientes.png", "Clientes"},
            {"04-colaboradores.png", "Colaboradores"},
            {"05-prospeccao.png", "Prospecção"},
            {"06-inteligencia.png", "Inteligência"},
            {"07-contratos.png", "Contratos"},
            {"08-financeiro.png", "Financeiro"},
            {"09-diretoria.png", "Diretoria"},
            {"10-perfil.png", "Meu Perfil"},
        };

        auto capturar = std::make_shared<std::function<void(int)>>();
        *capturar = [&app, diretorio, janela, paginas, capturar](int indice) {
            if (indice >= paginas.size()) {
                janela->close();
                app.quit();
                return;
            }

            const auto pagina = paginas.at(indice);
            for (QPushButton *botao : janela->findChildren<QPushButton *>()) {
                if (botao->text().contains(pagina.second)) {
                    botao->click();
                    break;
                }
            }

            QTimer::singleShot(2200, &app, [&app, diretorio, janela, pagina, capturar, indice]() {
                janela->grab().save(QDir(diretorio).filePath(pagina.first));
                (*capturar)(indice + 1);
            });
        };

        QTimer::singleShot(800, &app, [capturar]() { (*capturar)(0); });
    });

    return app.exec();
}

int main(int argc, char *argv[])
{
    QApplication app(argc, argv);
    app.setApplicationName("EJM");
    app.setApplicationVersion("0.3.0");
    app.setStyle(QStyleFactory::create("Fusion"));
    app.setFont(QFont("DejaVu Sans", 10));

    QPalette p;
    p.setColor(QPalette::Window, QColor(241, 245, 249));
    p.setColor(QPalette::WindowText, QColor(15, 23, 42));
    p.setColor(QPalette::Base, Qt::white);
    p.setColor(QPalette::AlternateBase, QColor(248, 250, 252));
    p.setColor(QPalette::ToolTipBase, QColor(15, 23, 42));
    p.setColor(QPalette::ToolTipText, Qt::white);
    p.setColor(QPalette::Text, QColor(15, 23, 42));
    p.setColor(QPalette::Button, Qt::white);
    p.setColor(QPalette::ButtonText, QColor(15, 23, 42));
    p.setColor(QPalette::BrightText, QColor(239, 68, 68));
    p.setColor(QPalette::Link, QColor(37, 99, 235));
    p.setColor(QPalette::Highlight, QColor(37, 99, 235));
    p.setColor(QPalette::HighlightedText, Qt::white);
    p.setColor(QPalette::Disabled, QPalette::Text, QColor(148, 163, 184));
    p.setColor(QPalette::Disabled, QPalette::ButtonText, QColor(148, 163, 184));
    app.setPalette(p);

    app.setStyleSheet(ESTILO_GLOBAL);

    const QString diretorioCapturas = qEnvironmentVariable("EJM_SCREENSHOT_DIR");
    const QString tokenCapturas = qEnvironmentVariable("EJM_SCREENSHOT_TOKEN");
    if (!diretorioCapturas.isEmpty() && !tokenCapturas.isEmpty()) {
        const QJsonObject usuario = QJsonDocument::fromJson(
            qEnvironmentVariable("EJM_SCREENSHOT_USER").toUtf8()).object();
        return executarCapturas(app, diretorioCapturas, tokenCapturas, usuario);
    }

    LoginWindow loginWindow;

    if (loginWindow.exec() == QDialog::Accepted) {
        MainWindow mainWindow(loginWindow.getAuthToken(), loginWindow.getUserInfo());
        mainWindow.show();
        return app.exec();
    }

    return 0;
}
