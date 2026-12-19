#include "application.h"

#include <QtGui/QIcon>
#include <QtWidgets/QApplication>
#include <QtWidgets/QStyleFactory>

#include <memory>
#include <string>
#include <vector>

namespace {
// QApplication keeps references to argc and argv, so they must outlive it.
std::vector<std::string> g_args;
std::vector<char*> g_argv;
int g_argc = 0;
std::unique_ptr<QApplication> g_app;
}

void arm_gui_create_application(rust::Slice<const rust::String> args, rust::Str version)
{
    for (const auto& a : args)
        g_args.emplace_back(a.data(), a.size());
    for (auto& a : g_args)
        g_argv.push_back(a.data());
    g_argv.push_back(nullptr);
    g_argc = static_cast<int>(g_args.size());

    g_app = std::make_unique<QApplication>(g_argc, g_argv.data());
#ifdef Q_OS_WIN
    // The windowsvista widget style forces a light palette, which Qt Quick
    // Controls inherit. Fusion lets Qt apply Windows' dark palette instead.
    if (qEnvironmentVariableIsEmpty("QT_STYLE_OVERRIDE"))
        QApplication::setStyle(QStyleFactory::create(QStringLiteral("Fusion")));
#endif
    QApplication::setOrganizationName(QStringLiteral("arm"));
    QApplication::setApplicationName(QStringLiteral("arm-gui"));
    QApplication::setApplicationVersion(QString::fromUtf8(version.data(), static_cast<qsizetype>(version.size())));
    QApplication::setWindowIcon(QIcon(QStringLiteral(":/qt/qml/ArmGui/resources/arm-gui.png")));
    QApplication::setDesktopFileName(QStringLiteral("io.github.nirwin81.ArmGui"));
}

int arm_gui_exec()
{
    return QApplication::exec();
}

void arm_gui_destroy_application()
{
    g_app.reset();
}
