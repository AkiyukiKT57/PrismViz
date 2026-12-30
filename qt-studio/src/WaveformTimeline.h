#pragma once

#include <QVector>
#include <QWidget>

class WaveformTimeline : public QWidget {
    Q_OBJECT
public:
    explicit WaveformTimeline(QWidget* parent = nullptr);

    void setPeaks(const QVector<float>& peaks);
    void setDuration(float durationSec);
    void setCurrentTime(float timeSec);
    void setLyricCues(const QVector<float>& startTimesSec);

    void setInPoint(float inSec);
    void setOutPoint(float outSec);
    void clearRange();

    bool hasRange() const noexcept { return m_rangeActive; }
    float inPoint() const noexcept { return m_inSec; }
    float outPoint() const noexcept { return m_outSec; }
    float duration() const noexcept { return m_durationSec; }

    static QString formatTime(float sec);

signals:
    void seekRequested(float timeSec);
    void rangeChanged(float inSec, float outSec, bool active);

protected:
    void paintEvent(QPaintEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void mouseMoveEvent(QMouseEvent* event) override;
    void mouseReleaseEvent(QMouseEvent* event) override;
    void leaveEvent(QEvent* event) override;

private:
    enum class DragMode {
        None,
        Scrub,
        InHandle,
        OutHandle,
    };

    QRectF waveRect() const;
    float xToTime(qreal x) const;
    qreal timeToX(float sec) const;
    DragMode hitTest(const QPointF& pos) const;

    QVector<float> m_peaks;
    QVector<float> m_lyricCues;
    float m_durationSec = 0.0f;
    float m_currentTimeSec = 0.0f;

    bool m_rangeActive = false;
    float m_inSec = 0.0f;
    float m_outSec = 0.0f;

    DragMode m_dragMode = DragMode::None;
    bool m_hovering = false;
    qreal m_hoverX = 0.0;
};
