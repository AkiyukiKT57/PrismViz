#pragma once

#include <QColor>
#include <QImage>
#include <QQuickPaintedItem>

class PrismViewportItem : public QQuickPaintedItem {
    Q_OBJECT
    Q_PROPERTY(QColor stageColor READ stageColor WRITE setStageColor NOTIFY stageColorChanged)
    Q_PROPERTY(QColor borderColor READ borderColor WRITE setBorderColor NOTIFY borderColorChanged)
    Q_PROPERTY(qreal cornerRadius READ cornerRadius WRITE setCornerRadius NOTIFY cornerRadiusChanged)

public:
    explicit PrismViewportItem(QQuickItem* parent = nullptr);

    void setFrame(const QImage& frame);

    QColor stageColor() const { return m_stageColor; }
    void setStageColor(const QColor& c);

    QColor borderColor() const { return m_borderColor; }
    void setBorderColor(const QColor& c);

    qreal cornerRadius() const { return m_cornerRadius; }
    void setCornerRadius(qreal r);

    void paint(QPainter* painter) override;

signals:
    void stageColorChanged();
    void borderColorChanged();
    void cornerRadiusChanged();

private:
    QImage m_frame;
    QColor m_stageColor{18, 20, 24};
    QColor m_borderColor{255, 255, 255, 34};
    qreal m_cornerRadius = 8.0;
};
