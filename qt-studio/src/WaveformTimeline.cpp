#include "WaveformTimeline.h"

#include <QFontMetrics>
#include <QLinearGradient>
#include <QMouseEvent>
#include <QPainter>
#include <QToolTip>
#include <algorithm>
#include <cmath>

WaveformTimeline::WaveformTimeline(QWidget* parent)
    : QWidget(parent) {
    setMinimumHeight(74);
    setMaximumHeight(92);
    setMouseTracking(true);
    setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
    setCursor(Qt::PointingHandCursor);
}

QString WaveformTimeline::formatTime(float sec) {
    const float clamped = std::max(0.0f, sec);
    const int mins = static_cast<int>(clamped) / 60;
    const float rem = clamped - mins * 60.0f;
    const int secs = static_cast<int>(rem);
    const int tenths = static_cast<int>(std::floor((rem - secs) * 10.0f + 0.001f));
    return QStringLiteral("%1:%2.%3")
        .arg(mins, 2, 10, QChar('0'))
        .arg(secs, 2, 10, QChar('0'))
        .arg(std::clamp(tenths, 0, 9));
}

void WaveformTimeline::setPeaks(const QVector<float>& peaks) {
    m_peaks = peaks;
    update();
}

void WaveformTimeline::setDuration(float durationSec) {
    m_durationSec = std::max(0.0f, durationSec);
    if (m_rangeActive) {
        m_inSec = std::clamp(m_inSec, 0.0f, m_durationSec);
        m_outSec = std::clamp(m_outSec, 0.0f, m_durationSec);
        if (m_outSec - m_inSec < 0.2f) {
            m_rangeActive = false;
        }
    }
    update();
}

void WaveformTimeline::setCurrentTime(float timeSec) {
    if (m_dragMode == DragMode::Scrub) {
        return;
    }
    m_currentTimeSec = (m_durationSec > 0.0f) ? std::clamp(timeSec, 0.0f, m_durationSec) : 0.0f;
    update();
}

void WaveformTimeline::setLyricCues(const QVector<float>& startTimesSec) {
    m_lyricCues = startTimesSec;
    update();
}

void WaveformTimeline::setInPoint(float inSec) {
    if (m_durationSec <= 0.0f) {
        return;
    }
    const float clamped = std::clamp(inSec, 0.0f, std::max(0.0f, m_durationSec - 0.2f));
    m_inSec = clamped;
    if (!m_rangeActive || m_outSec <= m_inSec + 0.2f) {
        m_outSec = m_durationSec;
    }
    m_rangeActive = true;
    emit rangeChanged(m_inSec, m_outSec, true);
    update();
}

void WaveformTimeline::setOutPoint(float outSec) {
    if (m_durationSec <= 0.0f) {
        return;
    }
    const float clamped = std::clamp(outSec, 0.2f, m_durationSec);
    m_outSec = clamped;
    if (!m_rangeActive || m_inSec >= m_outSec - 0.2f) {
        m_inSec = 0.0f;
    }
    m_rangeActive = true;
    emit rangeChanged(m_inSec, m_outSec, true);
    update();
}

void WaveformTimeline::clearRange() {
    m_rangeActive = false;
    m_inSec = 0.0f;
    m_outSec = m_durationSec;
    emit rangeChanged(0.0f, m_durationSec, false);
    update();
}

QRectF WaveformTimeline::waveRect() const {
    return QRectF(rect()).adjusted(14.0, 14.0, -14.0, -16.0);
}

float WaveformTimeline::xToTime(qreal x) const {
    if (m_durationSec <= 0.0f) {
        return 0.0f;
    }
    const QRectF wr = waveRect();
    if (wr.width() <= 1.0) {
        return 0.0f;
    }
    const qreal norm = std::clamp((x - wr.left()) / wr.width(), 0.0, 1.0);
    return static_cast<float>(norm * m_durationSec);
}

qreal WaveformTimeline::timeToX(float sec) const {
    const QRectF wr = waveRect();
    if (m_durationSec <= 0.0f) {
        return wr.left();
    }
    const qreal norm = std::clamp(static_cast<qreal>(sec / m_durationSec), 0.0, 1.0);
    return wr.left() + norm * wr.width();
}

WaveformTimeline::DragMode WaveformTimeline::hitTest(const QPointF& pos) const {
    if (m_rangeActive && m_durationSec > 0.0f) {
        const qreal inX = timeToX(m_inSec);
        const qreal outX = timeToX(m_outSec);
        if (std::abs(pos.x() - inX) <= 7.0) {
            return DragMode::InHandle;
        }
        if (std::abs(pos.x() - outX) <= 7.0) {
            return DragMode::OutHandle;
        }
    }
    return DragMode::Scrub;
}

void WaveformTimeline::mousePressEvent(QMouseEvent* event) {
    if (event->button() != Qt::LeftButton || m_durationSec <= 0.0f) {
        QWidget::mousePressEvent(event);
        return;
    }
    m_dragMode = hitTest(event->position());
    const float t = xToTime(event->position().x());
    if (m_dragMode == DragMode::Scrub) {
        m_currentTimeSec = t;
        emit seekRequested(t);
    } else if (m_dragMode == DragMode::InHandle) {
        m_inSec = std::clamp(t, 0.0f, std::max(0.0f, m_outSec - 0.2f));
        emit rangeChanged(m_inSec, m_outSec, true);
    } else if (m_dragMode == DragMode::OutHandle) {
        m_outSec = std::clamp(t, std::min(m_durationSec, m_inSec + 0.2f), m_durationSec);
        emit rangeChanged(m_inSec, m_outSec, true);
    }
    update();
}

void WaveformTimeline::mouseMoveEvent(QMouseEvent* event) {
    m_hovering = true;
    m_hoverX = event->position().x();

    if (m_dragMode == DragMode::None) {
        const DragMode hoverHit = hitTest(event->position());
        if (hoverHit == DragMode::InHandle || hoverHit == DragMode::OutHandle) {
            setCursor(Qt::SizeHorCursor);
        } else {
            setCursor(Qt::PointingHandCursor);
        }
    }

    const float t = xToTime(event->position().x());
    if (m_dragMode == DragMode::Scrub) {
        m_currentTimeSec = t;
        emit seekRequested(t);
    } else if (m_dragMode == DragMode::InHandle) {
        m_inSec = std::clamp(t, 0.0f, std::max(0.0f, m_outSec - 0.2f));
        emit rangeChanged(m_inSec, m_outSec, true);
    } else if (m_dragMode == DragMode::OutHandle) {
        m_outSec = std::clamp(t, std::min(m_durationSec, m_inSec + 0.2f), m_durationSec);
        emit rangeChanged(m_inSec, m_outSec, true);
    }

    if (m_durationSec > 0.0f && waveRect().adjusted(-4, -14, 4, 16).contains(event->position())) {
        QToolTip::showText(
            event->globalPosition().toPoint(),
            formatTime(t),
            this
        );
    }
    update();
}

void WaveformTimeline::mouseReleaseEvent(QMouseEvent* event) {
    if (event->button() == Qt::LeftButton) {
        m_dragMode = DragMode::None;
        update();
    }
    QWidget::mouseReleaseEvent(event);
}

void WaveformTimeline::leaveEvent(QEvent*) {
    m_hovering = false;
    if (m_dragMode == DragMode::None) {
        setCursor(Qt::PointingHandCursor);
    }
    update();
}

void WaveformTimeline::paintEvent(QPaintEvent*) {
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing, true);

    const QRectF bounds = rect();
    p.fillRect(bounds, QColor("#12151e"));

    // Top subtle hairline divider
    p.setPen(QColor("#242a3a"));
    p.drawLine(bounds.topLeft(), bounds.topRight());

    const QRectF wr = waveRect();
    const qreal midY = wr.center().y();

    // Inner track trough
    p.setPen(QPen(QColor("#232939"), 1.0));
    p.setBrush(QColor("#0e1118"));
    p.drawRoundedRect(wr.adjusted(-2.0, -2.0, 2.0, 2.0), 6.0, 6.0);

    // Center axis baseline
    p.setPen(QColor(255, 255, 255, 20));
    p.drawLine(QPointF(wr.left(), midY), QPointF(wr.right(), midY));

    // Export In/Out shaded band
    if (m_rangeActive && m_durationSec > 0.0f) {
        const qreal inX = timeToX(m_inSec);
        const qreal outX = timeToX(m_outSec);
        const QRectF selRect(inX, wr.top() - 2.0, std::max(2.0, outX - inX), wr.height() + 4.0);
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(56, 189, 248, 35));
        p.drawRect(selRect);
    }

    // Subtle lyric cue tick marks along top edge
    if (m_durationSec > 0.0f && !m_lyricCues.isEmpty()) {
        p.setPen(QPen(QColor(125, 211, 252, 115), 1.5));
        for (float cueSec : m_lyricCues) {
            if (cueSec < 0.0f || cueSec > m_durationSec) {
                continue;
            }
            const qreal cx = timeToX(cueSec);
            p.drawLine(QPointF(cx, wr.top() - 7.0), QPointF(cx, wr.top() - 2.0));
        }
    }

    // Mirrored waveform bars
    const qreal playX = timeToX(m_currentTimeSec);
    if (!m_peaks.isEmpty() && wr.width() > 4.0) {
        constexpr qreal kBarPitch = 3.0;
        constexpr qreal kBarWidth = 1.85;
        const int numCols = std::max(1, static_cast<int>(wr.width() / kBarPitch));
        const qreal halfH = std::max(4.0, wr.height() * 0.44);

        QLinearGradient playedGrad(0.0, midY - halfH, 0.0, midY + halfH);
        playedGrad.setColorAt(0.0, QColor("#7dd3fc"));
        playedGrad.setColorAt(0.5, QColor("#38bdf8"));
        playedGrad.setColorAt(1.0, QColor("#0284c7"));

        for (int i = 0; i < numCols; ++i) {
            const qreal u = static_cast<qreal>(i) / std::max(1, numCols - 1);
            const int srcIdx = std::clamp(static_cast<int>(u * (m_peaks.size() - 1)), 0, static_cast<int>(m_peaks.size() - 1));
            const float peak = std::clamp(m_peaks[srcIdx], 0.03f, 1.0f);
            const qreal barHalfH = std::max(1.5, peak * halfH);
            const qreal bx = wr.left() + i * kBarPitch;

            p.setPen(Qt::NoPen);
            if (bx <= playX) {
                p.setBrush(playedGrad);
            } else {
                p.setBrush(QColor("#384152"));
            }
            p.drawRoundedRect(QRectF(bx, midY - barHalfH, kBarWidth, barHalfH * 2.0), 0.9, 0.9);
        }
    } else {
        p.setPen(QColor("#5f6b82"));
        p.drawText(wr, Qt::AlignCenter, QStringLiteral("等待音频波形数据..."));
    }

    // Export In/Out vertical brackets [  ]
    if (m_rangeActive && m_durationSec > 0.0f) {
        const qreal inX = timeToX(m_inSec);
        const qreal outX = timeToX(m_outSec);
        const qreal top = wr.top() - 4.0;
        const qreal bot = wr.bottom() + 4.0;

        QPen bracketPen(QColor("#38bdf8"), 2.2);
        bracketPen.setCapStyle(Qt::RoundCap);
        p.setPen(bracketPen);

        // Left '[' bracket
        p.drawLine(QPointF(inX, top), QPointF(inX, bot));
        p.drawLine(QPointF(inX, top), QPointF(inX + 6.0, top));
        p.drawLine(QPointF(inX, bot), QPointF(inX + 6.0, bot));

        // Right ']' bracket
        p.drawLine(QPointF(outX, top), QPointF(outX, bot));
        p.drawLine(QPointF(outX, top), QPointF(outX - 6.0, top));
        p.drawLine(QPointF(outX, bot), QPointF(outX - 6.0, bot));

        // Small range duration tag along bottom
        QFont tagFont = p.font();
        tagFont.setPointSizeF(8.0);
        p.setFont(tagFont);
        const QString tag = QStringLiteral("导出选区 %1 → %2 (%3s)")
            .arg(formatTime(m_inSec))
            .arg(formatTime(m_outSec))
            .arg(m_outSec - m_inSec, 0, 'f', 1);
        p.setPen(QColor("#7dd3fc"));
        const QRectF tagRect(wr.left(), wr.bottom() + 1.0, wr.width(), 14.0);
        p.drawText(tagRect, Qt::AlignCenter, tag);
    }

    // Hover cursor guide line
    if (m_hovering && m_durationSec > 0.0f && m_hoverX >= wr.left() && m_hoverX <= wr.right()) {
        p.setPen(QPen(QColor(255, 255, 255, 65), 1.0, Qt::DashLine));
        p.drawLine(QPointF(m_hoverX, wr.top() - 2.0), QPointF(m_hoverX, wr.bottom() + 2.0));
    }

    // Crisp playhead needle
    if (m_durationSec > 0.0f) {
        p.setPen(QPen(QColor("#f8fafc"), 1.8));
        p.drawLine(QPointF(playX, wr.top() - 4.0), QPointF(playX, wr.bottom() + 4.0));
        QPolygonF head;
        head << QPointF(playX - 5.0, wr.top() - 8.0)
             << QPointF(playX + 5.0, wr.top() - 8.0)
             << QPointF(playX, wr.top() - 2.0);
        p.setPen(Qt::NoPen);
        p.setBrush(QColor("#38bdf8"));
        p.drawPolygon(head);
    }

    // Corner timestamp ruler hints
    QFont tf = p.font();
    tf.setFamilies({QStringLiteral("JetBrains Mono"), QStringLiteral("Noto Sans Mono")});
    tf.setPointSizeF(7.8);
    p.setFont(tf);
    p.setPen(QColor("#67728a"));
    p.drawText(QRectF(wr.left(), wr.bottom() + 2.0, 64.0, 12.0), Qt::AlignLeft | Qt::AlignVCenter, QStringLiteral("00:00.0"));
    if (m_durationSec > 0.0f) {
        p.drawText(
            QRectF(wr.right() - 64.0, wr.bottom() + 2.0, 64.0, 12.0),
            Qt::AlignRight | Qt::AlignVCenter,
            formatTime(m_durationSec)
        );
    }
}
