#include "PrismViewportItem.h"

#include <QPainter>
#include <QPainterPath>
#include <algorithm>

PrismViewportItem::PrismViewportItem(QQuickItem* parent)
    : QQuickPaintedItem(parent) {
    setOpaquePainting(false);
    setAntialiasing(true);
    setRenderTarget(QQuickPaintedItem::Image);
}

void PrismViewportItem::setFrame(const QImage& frame) {
    m_frame = frame;
    update();
}

void PrismViewportItem::setStageColor(const QColor& c) {
    if (m_stageColor != c) {
        m_stageColor = c;
        emit stageColorChanged();
        update();
    }
}

void PrismViewportItem::setBorderColor(const QColor& c) {
    if (m_borderColor != c) {
        m_borderColor = c;
        emit borderColorChanged();
        update();
    }
}

void PrismViewportItem::setCornerRadius(qreal r) {
    if (!qFuzzyCompare(m_cornerRadius, r)) {
        m_cornerRadius = r;
        emit cornerRadiusChanged();
        update();
    }
}

void PrismViewportItem::paint(QPainter* painter) {
    const QRectF bounds(0.0, 0.0, width(), height());
    if (bounds.width() <= 1.0 || bounds.height() <= 1.0) {
        return;
    }

    painter->setRenderHint(QPainter::Antialiasing, true);
    painter->setRenderHint(QPainter::SmoothPixmapTransform, true);

    if (m_frame.isNull() || m_frame.width() <= 0 || m_frame.height() <= 0) {
        QPainterPath bgPath;
        bgPath.addRoundedRect(bounds.adjusted(1.0, 1.0, -1.0, -1.0), m_cornerRadius, m_cornerRadius);
        painter->fillPath(bgPath, m_stageColor);
        painter->setPen(QPen(m_borderColor, 1.0));
        painter->drawPath(bgPath);
        return;
    }

    const qreal imgAspect = static_cast<qreal>(m_frame.width()) / static_cast<qreal>(m_frame.height());
    const qreal pad = 6.0;
    const QRectF avail = bounds.adjusted(pad, pad, -pad, -pad);

    qreal drawW = avail.width();
    qreal drawH = drawW / imgAspect;
    if (drawH > avail.height()) {
        drawH = avail.height();
        drawW = drawH * imgAspect;
    }

    const QRectF target(
        avail.center().x() - drawW * 0.5,
        avail.center().y() - drawH * 0.5,
        drawW,
        drawH
    );

    // Subtle elevation shadow beneath video frame
    QPainterPath shadowPath;
    shadowPath.addRoundedRect(target.translated(0.0, 2.0).adjusted(-1.0, -1.0, 1.0, 2.0), m_cornerRadius + 1.0, m_cornerRadius + 1.0);
    painter->fillPath(shadowPath, QColor(0, 0, 0, 56));

    // Clipped rounded video viewport
    painter->save();
    QPainterPath clipPath;
    clipPath.addRoundedRect(target, m_cornerRadius, m_cornerRadius);
    painter->setClipPath(clipPath);
    painter->drawImage(target, m_frame);
    painter->restore();

    // Subtle 1px Breeze hairline border
    painter->setPen(QPen(m_borderColor, 1.0));
    painter->setBrush(Qt::NoBrush);
    painter->drawRoundedRect(target.adjusted(0.5, 0.5, -0.5, -0.5), m_cornerRadius, m_cornerRadius);
}
