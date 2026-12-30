#pragma once

#include <QHash>
#include <QImage>
#include <QMutex>
#include <QQuickImageProvider>
#include <QString>

class PresetThumbProvider : public QQuickImageProvider {
public:
    PresetThumbProvider();

    void setThumbnail(const QString& slug, const QImage& image);
    QImage requestImage(const QString& id, QSize* size, const QSize& requestedSize) override;

private:
    mutable QMutex m_mutex;
    QHash<QString, QImage> m_thumbs;
};
