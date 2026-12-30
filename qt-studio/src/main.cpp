#include "MainWindow.h"
#include "StudioTheme.h"

#include <QApplication>
#include <QCommandLineOption>
#include <QCommandLineParser>
#include <QDir>
#include <QFileInfo>
#include <QTimer>

int main(int argc, char* argv[]) {
    QApplication::setHighDpiScaleFactorRoundingPolicy(Qt::HighDpiScaleFactorRoundingPolicy::PassThrough);
    QApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("PrismViz Studio"));
    app.setOrganizationName(QStringLiteral("PrismViz"));
    app.setPalette(PrismTheme::buildDarkPalette());
    app.setStyleSheet(PrismTheme::buildStyleSheet());

    QCommandLineParser parser;
    parser.setApplicationDescription(QStringLiteral("PrismViz native Qt 6 Studio GUI"));
    parser.addHelpOption();

    QCommandLineOption audioOpt(
        QStringLiteral("audio"),
        QStringLiteral("启动时预加载的音频文件路径"),
        QStringLiteral("path")
    );
    QCommandLineOption presetOpt(
        QStringLiteral("preset"),
        QStringLiteral("启动时应用的预设名称 (glass, cd, fluid, pulse, retro, minority, sky-halo, editorial)"),
        QStringLiteral("slug")
    );
    QCommandLineOption screenshotOpt(
        QStringLiteral("screenshot"),
        QStringLiteral("渲染 4 帧后保存窗口截图到指定 PNG 路径并退出"),
        QStringLiteral("out.png")
    );
    parser.addOption(audioOpt);
    parser.addOption(presetOpt);
    parser.addOption(screenshotOpt);
    parser.process(app);

    const QString audioPath = parser.value(audioOpt);
    const QString presetSlug = parser.value(presetOpt);
    const QString screenshotPath = parser.value(screenshotOpt);

    MainWindow window(audioPath, presetSlug);
    window.show();

    if (!screenshotPath.isEmpty()) {
        // Ensure parent directory exists, render 4 warm-up frames so preview & thumbnails settle, grab window, exit 0.
        const QFileInfo fi(screenshotPath);
        if (!fi.dir().exists()) {
            fi.dir().mkpath(QStringLiteral("."));
        }
        int* frameCounter = new int(0);
        auto* shotTimer = new QTimer(&window);
        shotTimer->setInterval(25);
        QObject::connect(shotTimer, &QTimer::timeout, &window, [&window, &app, shotTimer, frameCounter, screenshotPath]() {
            window.renderSingleTick(1.0f / 60.0f);
            (*frameCounter)++;
            if (*frameCounter >= 4) {
                shotTimer->stop();
                QApplication::processEvents();
                window.grab().save(screenshotPath, "PNG");
                delete frameCounter;
                app.exit(0);
            }
        });
        shotTimer->start();
    }

    return app.exec();
}
