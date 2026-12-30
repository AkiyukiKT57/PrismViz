#include "PresetThumbProvider.h"

PresetThumbProvider::PresetThumbProvider()
    : QQuickImageProvider(QQuickImageProvider::Image) {}

void PresetThumbProvider::setThumbnail(const QString& slug, const QImage& image) {
    QMutexLocker locker(&m_mutex);
    m_thumbs.insert(slug, image.copy());
}

QImage PresetThumbProvider::requestImage(const QString& id, QSize* size, const QSize& requestedSize) {
    // Strip query string (?v=N) used for cache invalidation
    const qsizetype qIdx = id.indexOf(QLatin1Char('?'));
    const QString slug = (qIdx >= 0) ? id.left(qIdx) : id;

    QImage img;
    {
        QMutexLocker locker(&m_mutex);
        img = m_thumbs.value(slug);
    }

    if (img.isNull()) {
        const int w = requestedSize.width() > 0 ? requestedSize.width() : 192;
        const int h = requestedSize.height() > 0 ? requestedSize.height() : 108;
        img = QImage(w, h, QImage::Format_RGBA8888);
        img.fill(QColor(24, 28, 36));
    } else if (requestedSize.isValid() && requestedSize.width() > 0 && requestedSize.height() > 0) {
        img = img.scaled(requestedSize, Qt::KeepAspectRatioByExpanding, Qt::SmoothTransformation);
    }

    if (size) {
        *size = img.size();
    }
    return img;
}
