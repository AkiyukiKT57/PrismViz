#include "PresetThumbProvider.h"
#include "PrismController.h"
#include "PrismViewportItem.h"
#include "WaveformItem.h"

#include <KAboutData>
#include <KColorSchemeManager>
#include <KIconTheme>

#include <QApplication>
#include <QCommandLineOption>
#include <QCommandLineParser>
#include <QIcon>
#include <QImage>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QTimer>
#include <iostream>

int main(int argc, char* argv[]) {
    // Enable authentic Plasma / KDE Gears icon theme before QApplication starts
    KIconTheme::initTheme();

    QApplication app(argc, argv);
    app.setOrganizationName(QStringLiteral("PrismViz"));
    app.setOrganizationDomain(QStringLiteral("prismviz.org"));
    app.setApplicationName(QStringLiteral("prism-kde"));
    app.setApplicationDisplayName(QStringLiteral("PrismViz"));
    app.setApplicationVersion(QStringLiteral("1.0.0"));
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("view-media-visualization"), QIcon::fromTheme(QStringLiteral("multimedia-player"))));

    // Use native KDE Plasma qqc2-desktop-style unless overridden by environment
    if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE")) {
        QQuickStyle::setStyle(QStringLiteral("org.kde.desktop"));
    }

    // Use software scenegraph only in headless offscreen capture mode so grabWindow() always succeeds
    if (QGuiApplication::platformName() == QLatin1String("offscreen")) {
        QQuickWindow::setGraphicsApi(QSGRendererInterface::Software);
    }

    // Register KDE KAboutData for Kirigami Addons FormCard.AboutPage
    KAboutData aboutData(
        QStringLiteral("prism-kde"),
        QStringLiteral("PrismViz"),
        QStringLiteral("1.0.0"),
        QStringLiteral("面向 KDE Plasma / KDE Gears 生态的原生 3D 音频可视化与渲染工作室"),
        KAboutLicense::GPL_V3,
        QStringLiteral("© 2026 PrismViz Contributors")
    );
    aboutData.setDesktopFileName(QStringLiteral("org.prismviz.kde"));
    aboutData.addAuthor(
        QStringLiteral("AkiyukiKT"),
        QStringLiteral("项目设计与核心架构"),
        QString(),
        QStringLiteral("https://github.com/AkiyukiKT57/PrismViz")
    );
    aboutData.addComponent(QStringLiteral("PrismViz GPU Engine"), QStringLiteral("Rust + wgpu 30 (Vulkan) 3D 玻璃板与音频可视化核心"), QStringLiteral("1.0.0"));
    aboutData.addComponent(QStringLiteral("Kirigami & FormCard"), QStringLiteral("KDE Frameworks 6 现代化 Gears 界面组件库"));
    aboutData.addComponent(QStringLiteral("FFmpeg Pipeline"), QStringLiteral("NVENC / SVT-AV1 10-bit 软编与源音频流无损直拷"));
    KAboutData::setApplicationData(aboutData);

    QCommandLineParser parser;
    parser.setApplicationDescription(QStringLiteral("PrismViz KDE Gears — 音频可视化工作室"));
    parser.addHelpOption();
    parser.addVersionOption();

    const QCommandLineOption audioOpt(QStringList{QStringLiteral("a"), QStringLiteral("audio")}, QStringLiteral("启动时载入音频文件"), QStringLiteral("path"));
    const QCommandLineOption presetOpt(QStringList{QStringLiteral("p"), QStringLiteral("preset")}, QStringLiteral("启动时应用视觉预设"), QStringLiteral("slug"));
    const QCommandLineOption schemeOpt(QStringList{QStringLiteral("scheme")}, QStringLiteral("启动时切换 KDE 配色方案 ID（如 BreezeDark / BreezeLight）"), QStringLiteral("id"));
    const QCommandLineOption timeOpt(QStringList{QStringLiteral("t"), QStringLiteral("time")}, QStringLiteral("启动后跳转至指定秒数"), QStringLiteral("sec"));
    const QCommandLineOption shotOpt(QStringList{QStringLiteral("screenshot")}, QStringLiteral("渲染窗口截图至指定 PNG 后自动退出"), QStringLiteral("png"));
    parser.addOption(audioOpt);
    parser.addOption(presetOpt);
    parser.addOption(schemeOpt);
    parser.addOption(timeOpt);
    parser.addOption(shotOpt);
    parser.process(app);

    // Initialize KDE ColorSchemeManager so system Plasma colors apply seamlessly
    auto* schemeMgr = KColorSchemeManager::instance();
    if (parser.isSet(schemeOpt) && schemeMgr) {
        schemeMgr->activateSchemeId(parser.value(schemeOpt));
    }

    qmlRegisterType<PrismViewportItem>("org.prismviz.kde", 1, 0, "PrismViewport");
    qmlRegisterType<WaveformItem>("org.prismviz.kde", 1, 0, "WaveformTimeline");

    // Create thumbProvider & controller BEFORE QQmlApplicationEngine so C++ tears down
    // the QML tree first at exit and QML bindings never see a destroyed context property.
    auto* thumbProvider = new PresetThumbProvider();
    PrismController controller(
        thumbProvider,
        parser.value(audioOpt),
        parser.value(presetOpt)
    );

    if (parser.isSet(timeOpt)) {
        bool ok = false;
        const double seekSec = parser.value(timeOpt).toDouble(&ok);
        if (ok && seekSec >= 0.0) {
            controller.seek(seekSec);
            controller.renderImmediateFrame(0.016f);
        }
    }

    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("prismthumbs"), thumbProvider);
    engine.rootContext()->setContextProperty(QStringLiteral("prism"), &controller);

    QObject::connect(
        &engine,
        &QQmlApplicationEngine::objectCreationFailed,
        &app,
        []() { QCoreApplication::exit(1); },
        Qt::QueuedConnection
    );

    engine.loadFromModule(QStringLiteral("org.prismviz.kde"), QStringLiteral("Main"));
    if (engine.rootObjects().isEmpty()) {
        std::cerr << "Failed to load QML module org.prismviz.kde/Main\n";
        return 1;
    }

    if (parser.isSet(shotOpt)) {
        const QString outPath = parser.value(shotOpt);
        auto* win = qobject_cast<QQuickWindow*>(engine.rootObjects().first());
        if (win) {
            QTimer::singleShot(900, win, [win, &controller, outPath]() {
                controller.renderImmediateFrame(0.016f);
                const QImage img = win->grabWindow();
                if (!img.isNull()) {
                    img.save(outPath);
                }
                QCoreApplication::quit();
            });
        }
    }

    return app.exec();
}
