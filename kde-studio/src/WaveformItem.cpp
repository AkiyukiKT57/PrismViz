#include "WaveformItem.h"

#include <QCursor>
#include <QHoverEvent>
#include <QMouseEvent>
#include <QPainter>
#include <QPainterPath>
#include <algorithm>
#include <cmath>

WaveformItem::WaveformItem(QQuickItem* parent)
    : QQuickPaintedItem(parent) {
    setAcceptedMouseButtons(Qt::LeftButton);
    setAcceptHoverEvents(true);
    setAntialiasing(true);
    setCursor(Qt::PointingHandCursor);
}

QVariantList WaveformItem::peaks() const {
    QVariantList out;
    out.reserve(m_peaks.size());
    for (float v : m_peaks) {
        out.append(static_cast<double>(v));
    }
    return out;
}

void WaveformItem::setPeaks(const QVariantList& list) {
    m_peaks.clear();
    m_peaks.reserve(list.size());
    for (const QVariant& v : list) {
        m_peaks.append(static_cast<float>(v.toDouble()));
    }
    emit peaksChanged();
    update();
}

void WaveformItem::setDurationSec(double sec) {
    const double clamped = std::max(0.1, sec);
    if (!qFuzzyCompare(m_durationSec, clamped)) {
        m_durationSec = clamped;
        emit durationSecChanged();
        update();
    }
}

void WaveformItem::setCurrentTimeSec(double sec) {
    const double clamped = std::clamp(sec, 0.0, m_durationSec);
    if (std::abs(m_currentTimeSec - clamped) > 0.004) {
        m_currentTimeSec = clamped;
        emit currentTimeSecChanged();
        update();
    }
}

void WaveformItem::setRangeInSec(double sec) {
    if (!qFuzzyCompare(m_rangeInSec, sec)) {
        m_rangeInSec = sec;
        emit rangeChanged();
        update();
    }
}

void WaveformItem::setRangeOutSec(double sec) {
    if (!qFuzzyCompare(m_rangeOutSec, sec)) {
        m_rangeOutSec = sec;
        emit rangeChanged();
        update();
    }
}

void WaveformItem::setRangeActive(bool active) {
    if (m_rangeActive != active) {
        m_rangeActive = active;
        emit rangeChanged();
        update();
    }
}

void WaveformItem::setBackgroundColor(const QColor& c) { if (m_bgColor != c) { m_bgColor = c; emit themeChanged(); update(); } }
void WaveformItem::setBorderColor(const QColor& c) { if (m_borderColor != c) { m_borderColor = c; emit themeChanged(); update(); } }
void WaveformItem::setAccentColor(const QColor& c) { if (m_accentColor != c) { m_accentColor = c; emit themeChanged(); update(); } }
void WaveformItem::setUnplayedColor(const QColor& c) { if (m_unplayedColor != c) { m_unplayedColor = c; emit themeChanged(); update(); } }
void WaveformItem::setTextColor(const QColor& c) { if (m_textColor != c) { m_textColor = c; emit themeChanged(); update(); } }
void WaveformItem::setHandleColor(const QColor& c) { if (m_handleColor != c) { m_handleColor = c; emit themeChanged(); update(); } }

QRectF WaveformItem::waveRect() const {
    return QRectF(8.0, 4.0, std::max(10.0, width() - 16.0), std::max(10.0, height() - 18.0));
}

double WaveformItem::xToTime(double x) const {
    const QRectF wr = waveRect();
    const double t = std::clamp((x - wr.left()) / std::max(1.0, wr.width()), 0.0, 1.0);
    return t * m_durationSec;
}

double WaveformItem::timeToX(double sec) const {
    const QRectF wr = waveRect();
    const double t = std::clamp(sec / std::max(0.1, m_durationSec), 0.0, 1.0);
    return wr.left() + t * wr.width();
}

QString WaveformItem::formatShortTime(double sec) {
    const double s = std::max(0.0, sec);
    const int mins = static_cast<int>(s) / 60;
    const double rem = s - mins * 60.0;
    return QStringLiteral("%1:%2")
        .arg(mins, 2, 10, QLatin1Char('0'))
        .arg(rem, 4, 'f', 1, QLatin1Char('0'));
}

void WaveformItem::paint(QPainter* painter) {
    const QRectF wr = waveRect();
    if (wr.width() < 4.0 || wr.height() < 4.0) {
        return;
    }

    painter->setRenderHint(QPainter::Antialiasing, true);

    // Rounded subtle track well using Kirigami.Theme view background
    QPainterPath wellPath;
    wellPath.addRoundedRect(wr, 5.0, 5.0);
    painter->fillPath(wellPath, m_bgColor);

    // Subtle center horizon line
    const double midY = wr.center().y();
    QColor guide = m_borderColor;
    guide.setAlphaF(std::min(guide.alphaF(), 0.35f));
    painter->setPen(QPen(guide, 1.0));
    painter->drawLine(QPointF(wr.left() + 4.0, midY), QPointF(wr.right() - 4.0, midY));

    // Export In/Out range shaded region
    if (m_rangeActive && m_rangeOutSec > m_rangeInSec + 0.05) {
        const double xIn = timeToX(m_rangeInSec);
        const double xOut = timeToX(m_rangeOutSec);
        QColor tint = m_handleColor;
        tint.setAlphaF(0.16);
        painter->fillRect(QRectF(xIn, wr.top() + 1.0, xOut - xIn, wr.height() - 2.0), tint);
    }

    // Mirrored waveform bars
    const double playX = timeToX(m_currentTimeSec);
    if (!m_peaks.isEmpty()) {
        const int n = m_peaks.size();
        const double step = wr.width() / static_cast<double>(n);
        const double barW = std::max(1.2, step * 0.62);
        const double maxHalfH = wr.height() * 0.43;

        QColor playedGrad = m_accentColor;
        QColor unplayed = m_unplayedColor;

        for (int i = 0; i < n; ++i) {
            const double cx = wr.left() + (static_cast<double>(i) + 0.5) * step;
            const double amp = std::clamp(static_cast<double>(m_peaks[i]), 0.03, 1.0);
            const double h = std::max(1.5, amp * maxHalfH);
            const QRectF bar(cx - barW * 0.5, midY - h, barW, h * 2.0);
            painter->fillRect(bar, (cx <= playX) ? playedGrad : unplayed);
        }
    }

    // Export In/Out handles
    if (m_rangeActive && m_rangeOutSec > m_rangeInSec + 0.05) {
        const double xIn = timeToX(m_rangeInSec);
        const double xOut = timeToX(m_rangeOutSec);
        painter->setPen(QPen(m_handleColor, 2.0));
        painter->drawLine(QPointF(xIn, wr.top()), QPointF(xIn, wr.bottom()));
        painter->drawLine(QPointF(xOut, wr.top()), QPointF(xOut, wr.bottom()));

        painter->setBrush(m_handleColor);
        painter->setPen(Qt::NoPen);
        painter->drawRoundedRect(QRectF(xIn - 3.5, wr.top(), 7.0, 10.0), 2.0, 2.0);
        painter->drawRoundedRect(QRectF(xOut - 3.5, wr.top(), 7.0, 10.0), 2.0, 2.0);
    }

    // Hover indicator & time tooltip
    if (m_hovering && m_hoverX >= wr.left() && m_hoverX <= wr.right()) {
        QColor hoverLine = m_textColor;
        hoverLine.setAlphaF(0.32);
        painter->setPen(QPen(hoverLine, 1.0, Qt::DashLine));
        painter->drawLine(QPointF(m_hoverX, wr.top() + 1.0), QPointF(m_hoverX, wr.bottom() - 1.0));
    }

    // Crisp playhead needle + diamond head
    painter->setPen(QPen(m_accentColor, 2.0));
    painter->drawLine(QPointF(playX, wr.top() + 1.0), QPointF(playX, wr.bottom() - 1.0));
    painter->setBrush(m_accentColor);
    painter->setPen(Qt::NoPen);
    QPolygonF cap;
    cap << QPointF(playX - 5.0, wr.top()) << QPointF(playX + 5.0, wr.top()) << QPointF(playX, wr.top() + 6.0);
    painter->drawPolygon(cap);

    // Outer 1px border
    painter->setPen(QPen(m_borderColor, 1.0));
    painter->setBrush(Qt::NoBrush);
    painter->drawRoundedRect(wr.adjusted(0.5, 0.5, -0.5, -0.5), 5.0, 5.0);

    // Subtle start / hover / end time labels along bottom ruler
    QFont f = painter->font();
    f.setPointSizeF(8.0);
    painter->setFont(f);
    QColor muted = m_textColor;
    muted.setAlphaF(0.62);
    painter->setPen(muted);
    const QRectF labelBand(wr.left(), wr.bottom() + 1.0, wr.width(), 13.0);
    painter->drawText(labelBand, Qt::AlignLeft | Qt::AlignVCenter, QStringLiteral("00:00.0"));
    painter->drawText(labelBand, Qt::AlignRight | Qt::AlignVCenter, formatShortTime(m_durationSec));
    if (m_hovering && m_hoverX >= wr.left() && m_hoverX <= wr.right()) {
        const QString hStr = formatShortTime(xToTime(m_hoverX));
        const double pillW = 48.0;
        const double pillX = std::clamp(m_hoverX - pillW * 0.5, wr.left() + 44.0, wr.right() - pillW - 44.0);
        painter->setPen(m_accentColor);
        painter->drawText(QRectF(pillX, wr.bottom() + 1.0, pillW, 13.0), Qt::AlignCenter, hStr);
    }
}

void WaveformItem::mousePressEvent(QMouseEvent* event) {
    if (event->button() != Qt::LeftButton) {
        return;
    }
    const double x = event->position().x();
    if (m_rangeActive && m_rangeOutSec > m_rangeInSec + 0.05) {
        const double dIn = std::abs(x - timeToX(m_rangeInSec));
        const double dOut = std::abs(x - timeToX(m_rangeOutSec));
        if (dIn <= 9.0 && dIn <= dOut) {
            m_drag = DragTarget::RangeIn;
            return;
        }
        if (dOut <= 9.0) {
            m_drag = DragTarget::RangeOut;
            return;
        }
    }
    m_drag = DragTarget::Playhead;
    const double t = xToTime(x);
    setCurrentTimeSec(t);
    emit seekRequested(t);
}

void WaveformItem::mouseMoveEvent(QMouseEvent* event) {
    const double x = event->position().x();
    const double t = xToTime(x);
    if (m_drag == DragTarget::Playhead) {
        setCurrentTimeSec(t);
        emit seekRequested(t);
    } else if (m_drag == DragTarget::RangeIn) {
        m_rangeInSec = std::clamp(t, 0.0, std::max(0.0, m_rangeOutSec - 0.25));
        emit rangeChanged();
        emit userRangeUpdated(m_rangeInSec, m_rangeOutSec, m_rangeActive);
        update();
    } else if (m_drag == DragTarget::RangeOut) {
        m_rangeOutSec = std::clamp(t, std::min(m_durationSec, m_rangeInSec + 0.25), m_durationSec);
        emit rangeChanged();
        emit userRangeUpdated(m_rangeInSec, m_rangeOutSec, m_rangeActive);
        update();
    }
}

void WaveformItem::mouseReleaseEvent(QMouseEvent*) {
    m_drag = DragTarget::None;
}

void WaveformItem::hoverMoveEvent(QHoverEvent* event) {
    m_hovering = true;
    m_hoverX = event->position().x();
    update();
}

void WaveformItem::hoverLeaveEvent(QHoverEvent*) {
    m_hovering = false;
    update();
}
