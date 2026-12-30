#pragma once

#include <QColor>
#include <QQuickPaintedItem>
#include <QVariantList>
#include <QVector>

class WaveformItem : public QQuickPaintedItem {
    Q_OBJECT
    Q_PROPERTY(QVariantList peaks READ peaks WRITE setPeaks NOTIFY peaksChanged)
    Q_PROPERTY(double durationSec READ durationSec WRITE setDurationSec NOTIFY durationSecChanged)
    Q_PROPERTY(double currentTimeSec READ currentTimeSec WRITE setCurrentTimeSec NOTIFY currentTimeSecChanged)
    Q_PROPERTY(double rangeInSec READ rangeInSec WRITE setRangeInSec NOTIFY rangeChanged)
    Q_PROPERTY(double rangeOutSec READ rangeOutSec WRITE setRangeOutSec NOTIFY rangeChanged)
    Q_PROPERTY(bool rangeActive READ rangeActive WRITE setRangeActive NOTIFY rangeChanged)

    // Semantic Kirigami.Theme colors bound directly from QML
    Q_PROPERTY(QColor backgroundColor READ backgroundColor WRITE setBackgroundColor NOTIFY themeChanged)
    Q_PROPERTY(QColor borderColor READ borderColor WRITE setBorderColor NOTIFY themeChanged)
    Q_PROPERTY(QColor accentColor READ accentColor WRITE setAccentColor NOTIFY themeChanged)
    Q_PROPERTY(QColor unplayedColor READ unplayedColor WRITE setUnplayedColor NOTIFY themeChanged)
    Q_PROPERTY(QColor textColor READ textColor WRITE setTextColor NOTIFY themeChanged)
    Q_PROPERTY(QColor handleColor READ handleColor WRITE setHandleColor NOTIFY themeChanged)

public:
    explicit WaveformItem(QQuickItem* parent = nullptr);

    QVariantList peaks() const;
    void setPeaks(const QVariantList& list);

    double durationSec() const { return m_durationSec; }
    void setDurationSec(double sec);

    double currentTimeSec() const { return m_currentTimeSec; }
    void setCurrentTimeSec(double sec);

    double rangeInSec() const { return m_rangeInSec; }
    void setRangeInSec(double sec);

    double rangeOutSec() const { return m_rangeOutSec; }
    void setRangeOutSec(double sec);

    bool rangeActive() const { return m_rangeActive; }
    void setRangeActive(bool active);

    QColor backgroundColor() const { return m_bgColor; }
    void setBackgroundColor(const QColor& c);
    QColor borderColor() const { return m_borderColor; }
    void setBorderColor(const QColor& c);
    QColor accentColor() const { return m_accentColor; }
    void setAccentColor(const QColor& c);
    QColor unplayedColor() const { return m_unplayedColor; }
    void setUnplayedColor(const QColor& c);
    QColor textColor() const { return m_textColor; }
    void setTextColor(const QColor& c);
    QColor handleColor() const { return m_handleColor; }
    void setHandleColor(const QColor& c);

    void paint(QPainter* painter) override;

signals:
    void peaksChanged();
    void durationSecChanged();
    void currentTimeSecChanged();
    void rangeChanged();
    void themeChanged();

    void seekRequested(double sec);
    void userRangeUpdated(double inSec, double outSec, bool active);

protected:
    void mousePressEvent(QMouseEvent* event) override;
    void mouseMoveEvent(QMouseEvent* event) override;
    void mouseReleaseEvent(QMouseEvent* event) override;
    void hoverMoveEvent(QHoverEvent* event) override;
    void hoverLeaveEvent(QHoverEvent* event) override;

private:
    enum class DragTarget { None, Playhead, RangeIn, RangeOut };

    QRectF waveRect() const;
    double xToTime(double x) const;
    double timeToX(double sec) const;
    static QString formatShortTime(double sec);

    QVector<float> m_peaks;
    double m_durationSec = 24.0;
    double m_currentTimeSec = 0.0;
    double m_rangeInSec = 0.0;
    double m_rangeOutSec = 0.0;
    bool m_rangeActive = false;

    DragTarget m_drag = DragTarget::None;
    bool m_hovering = false;
    double m_hoverX = 0.0;

    QColor m_bgColor{30, 34, 42};
    QColor m_borderColor{80, 88, 104, 90};
    QColor m_accentColor{61, 174, 233};
    QColor m_unplayedColor{140, 152, 170, 110};
    QColor m_textColor{239, 240, 241};
    QColor m_handleColor{246, 116, 0};
};
