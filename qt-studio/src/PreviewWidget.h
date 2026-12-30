#pragma once

#include <QImage>
#include <QSize>
#include <QWidget>

extern "C" {
#include "prism_ffi.h"
}

class PreviewWidget : public QWidget {
    Q_OBJECT
public:
    explicit PreviewWidget(QWidget* parent = nullptr);

    void setFrame(const QImage& image, const PrismTelemetry& telemetry, float fps);
    void setAspectHint(const QSize& size, const QString& label);
    void setShowHud(bool show);
    bool showHud() const noexcept { return m_showHud; }

signals:
    void clicked();

protected:
    void paintEvent(QPaintEvent* event) override;
    void mouseDoubleClickEvent(QMouseEvent* event) override;

private:
    QImage m_frame;
    PrismTelemetry m_telemetry{};
    float m_fps = 0.0f;
    QSize m_aspectHint{1280, 720};
    QString m_aspectLabel = QStringLiteral("16:9");
    bool m_showHud = true;
};
