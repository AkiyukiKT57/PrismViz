#include "PreviewWidget.h"

#include <QFontMetrics>
#include <QLinearGradient>
#include <QMouseEvent>
#include <QPainter>
#include <QPainterPath>
#include <QRadialGradient>
#include <algorithm>
#include <cmath>

PreviewWidget::PreviewWidget(QWidget* parent)
    : QWidget(parent) {
    setMinimumSize(360, 220);
    setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Expanding);
    setAttribute(Qt::WA_OpaquePaintEvent, true);
}

void PreviewWidget::setFrame(const QImage& image, const PrismTelemetry& telemetry, float fps) {
    if (!image.isNull()) {
        // Copy detached pixel buffer so caller may safely reuse scratch image across frames.
        m_frame = image.copy();
    }
    m_telemetry = telemetry;
    m_fps = fps;
    update();
}

void PreviewWidget::setAspectHint(const QSize& size, const QString& label) {
    m_aspectHint = size;
    m_aspectLabel = label;
    update();
}

void PreviewWidget::setShowHud(bool show) {
    m_showHud = show;
    update();
}

void PreviewWidget::mouseDoubleClickEvent(QMouseEvent* event) {
    if (event->button() == Qt::LeftButton) {
        emit clicked();
    }
    QWidget::mouseDoubleClickEvent(event);
}

void PreviewWidget::paintEvent(QPaintEvent*) {
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing, true);
    p.setRenderHint(QPainter::SmoothPixmapTransform, true);

    const QRectF bounds = rect();

    // Subtle dark stage backdrop with soft center glow
    p.fillRect(bounds, QColor("#0b0d13"));
    QRadialGradient stageGlow(bounds.center(), std::max(bounds.width(), bounds.height()) * 0.55);
    stageGlow.setColorAt(0.0, QColor(24, 32, 48, 95));
    stageGlow.setColorAt(1.0, QColor(11, 13, 19, 0));
    p.fillRect(bounds, stageGlow);

    // Subtle studio dot grid
    p.setPen(QColor(255, 255, 255, 10));
    constexpr int kGrid = 28;
    for (int x = kGrid / 2; x < width(); x += kGrid) {
        for (int y = kGrid / 2; y < height(); y += kGrid) {
            p.drawPoint(x, y);
        }
    }

    // Compute aspect-preserved display rectangle
    constexpr qreal kPad = 20.0;
    const QRectF avail = bounds.adjusted(kPad, kPad, -kPad, -kPad);
    if (avail.width() <= 8 || avail.height() <= 8) {
        return;
    }

    const qreal srcW = !m_frame.isNull() ? m_frame.width() : m_aspectHint.width();
    const qreal srcH = !m_frame.isNull() ? m_frame.height() : m_aspectHint.height();
    const qreal srcAspect = (srcH > 0.0) ? (srcW / srcH) : (16.0 / 9.0);
    const qreal dstAspect = avail.width() / avail.height();

    qreal drawW = avail.width();
    qreal drawH = avail.height();
    if (dstAspect > srcAspect) {
        drawW = drawH * srcAspect;
    } else {
        drawH = drawW / srcAspect;
    }
    const QRectF target(
        avail.center().x() - drawW * 0.5,
        avail.center().y() - drawH * 0.5,
        drawW,
        drawH
    );

    // Soft elevated drop shadow behind the video monitor frame
    for (int i = 4; i >= 1; --i) {
        const qreal spread = i * 4.5;
        QRectF sh = target.adjusted(-spread, -spread + 3.0, spread, spread + 6.0);
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(0, 0, 0, 26 + (5 - i) * 10));
        p.drawRoundedRect(sh, 10.0 + spread * 0.35, 10.0 + spread * 0.35);
    }

    // Video frame content clipped to rounded rect
    QPainterPath clipPath;
    clipPath.addRoundedRect(target, 8.0, 8.0);
    p.save();
    p.setClipPath(clipPath);
    if (!m_frame.isNull()) {
        p.drawImage(target, m_frame);
    } else {
        QLinearGradient placeholder(target.topLeft(), target.bottomRight());
        placeholder.setColorAt(0.0, QColor("#121722"));
        placeholder.setColorAt(1.0, QColor("#182032"));
        p.fillRect(target, placeholder);
        p.setPen(QColor("#7e8ca8"));
        QFont f = p.font();
        f.setPointSize(11);
        f.setBold(true);
        p.setFont(f);
        p.drawText(target, Qt::AlignCenter, QStringLiteral("正在初始化 PrismViz GPU 渲染器..."));
    }
    p.restore();

    // Crisp hairline monitor bezel
    p.setPen(QPen(QColor(255, 255, 255, 34), 1.0));
    p.setBrush(Qt::NoBrush);
    p.drawRoundedRect(target.adjusted(0.5, 0.5, -0.5, -0.5), 8.0, 8.0);

    if (!m_showHud) {
        return;
    }

    // Corner resolution pill (top-left of monitor)
    const QString resText = QStringLiteral("%1 · %2×%3")
        .arg(m_aspectLabel)
        .arg(m_telemetry.preview_width ? m_telemetry.preview_width : static_cast<uint32_t>(m_aspectHint.width()))
        .arg(m_telemetry.preview_height ? m_telemetry.preview_height : static_cast<uint32_t>(m_aspectHint.height()));

    QFont hudFont = p.font();
    hudFont.setFamilies({QStringLiteral("JetBrains Mono"), QStringLiteral("Noto Sans Mono"), QStringLiteral("Noto Sans CJK SC")});
    hudFont.setPointSizeF(8.8);
    hudFont.setWeight(QFont::DemiBold);
    p.setFont(hudFont);
    QFontMetrics fm(hudFont);

    const QRectF resPill(target.left() + 10.0, target.top() + 10.0, fm.horizontalAdvance(resText) + 18.0, 22.0);
    p.setPen(QPen(QColor(255, 255, 255, 30), 1.0));
    p.setBrush(QColor(11, 14, 22, 178));
    p.drawRoundedRect(resPill, 11.0, 11.0);
    p.setPen(QColor("#cbd5e1"));
    p.drawText(resPill, Qt::AlignCenter, resText);

    // Translucent telemetry HUD (top-right of monitor): FPS · Kick Beat bar · AGC gain
    const int fpsInt = static_cast<int>(std::lround(m_fps));
    const float beat = std::clamp(m_telemetry.beat, 0.0f, 1.0f);
    const int beatPct = static_cast<int>(std::lround(beat * 100.0f));
    const float agc = m_telemetry.agc_gain > 0.0f ? m_telemetry.agc_gain : 1.0f;

    const QString hudLeft = QStringLiteral("%1 FPS  ·  Kick %2%").arg(fpsInt, 2).arg(beatPct, 2);
    const QString hudRight = QStringLiteral("AGC %1x").arg(agc, 0, 'f', 2);

    const qreal barW = 46.0;
    const qreal hudW = fm.horizontalAdvance(hudLeft) + barW + fm.horizontalAdvance(hudRight) + 42.0;
    const QRectF hudRect(target.right() - hudW - 10.0, target.top() + 10.0, hudW, 24.0);

    p.setPen(QPen(QColor(56, 189, 248, 85), 1.0));
    p.setBrush(QColor(11, 14, 22, 190));
    p.drawRoundedRect(hudRect, 12.0, 12.0);

    qreal x = hudRect.left() + 11.0;
    const qreal midY = hudRect.center().y();

    p.setPen(QColor("#e2e8f0"));
    const QRectF leftRect(x, hudRect.top(), fm.horizontalAdvance(hudLeft) + 2.0, hudRect.height());
    p.drawText(leftRect, Qt::AlignVCenter | Qt::AlignLeft, hudLeft);
    x += fm.horizontalAdvance(hudLeft) + 8.0;

    // Kick meter bar
    const QRectF barBg(x, midY - 3.5, barW, 7.0);
    p.setPen(Qt::NoPen);
    p.setBrush(QColor(46, 54, 74, 210));
    p.drawRoundedRect(barBg, 3.5, 3.5);

    if (beat > 0.01f) {
        const QRectF barFill(x, midY - 3.5, std::max(4.0, barW * beat), 7.0);
        QLinearGradient meterGrad(barFill.left(), 0, barFill.right(), 0);
        meterGrad.setColorAt(0.0, QColor("#0284c7"));
        meterGrad.setColorAt(0.65, QColor("#38bdf8"));
        meterGrad.setColorAt(1.0, beat > 0.72f ? QColor("#fb923c") : QColor("#34d399"));
        p.setBrush(meterGrad);
        p.drawRoundedRect(barFill, 3.5, 3.5);
    }
    x += barW + 9.0;

    p.setPen(QColor("#7dd3fc"));
    const QRectF rightRect(x, hudRect.top(), fm.horizontalAdvance(hudRight) + 4.0, hudRect.height());
    p.drawText(rightRect, Qt::AlignVCenter | Qt::AlignLeft, hudRight);

    // Subtle left/right VU micro strips along bottom edge when playing
    if (m_telemetry.playing) {
        const float vuL = std::clamp(m_telemetry.vu_left, 0.0f, 1.0f);
        const float vuR = std::clamp(m_telemetry.vu_right, 0.0f, 1.0f);
        const qreal stripW = std::min(120.0, target.width() * 0.22);
        const qreal sy = target.bottom() - 8.0;
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(15, 17, 23, 140));
        p.drawRoundedRect(QRectF(target.left() + 12.0, sy, stripW, 3.0), 1.5, 1.5);
        p.drawRoundedRect(QRectF(target.right() - 12.0 - stripW, sy, stripW, 3.0), 1.5, 1.5);

        p.setBrush(QColor(56, 189, 248, 210));
        p.drawRoundedRect(QRectF(target.left() + 12.0, sy, stripW * vuL, 3.0), 1.5, 1.5);
        p.drawRoundedRect(QRectF(target.right() - 12.0 - stripW * vuR, sy, stripW * vuR, 3.0), 1.5, 1.5);
    }
}
