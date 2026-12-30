#include "PrismBridge.h"

#include <QByteArray>
#include <QJsonDocument>
#include <QJsonParseError>
#include <utility>

PrismBridge::PrismBridge(uint32_t previewWidth, uint32_t previewHeight)
    : m_ctx(prism_create(previewWidth, previewHeight)),
      m_previewWidth(previewWidth),
      m_previewHeight(previewHeight) {}

PrismBridge::~PrismBridge() {
    if (m_ctx) {
        prism_destroy(m_ctx);
        m_ctx = nullptr;
    }
}

PrismBridge::PrismBridge(PrismBridge&& other) noexcept
    : m_ctx(std::exchange(other.m_ctx, nullptr)),
      m_previewWidth(other.m_previewWidth),
      m_previewHeight(other.m_previewHeight) {}

PrismBridge& PrismBridge::operator=(PrismBridge&& other) noexcept {
    if (this != &other) {
        if (m_ctx) {
            prism_destroy(m_ctx);
        }
        m_ctx = std::exchange(other.m_ctx, nullptr);
        m_previewWidth = other.m_previewWidth;
        m_previewHeight = other.m_previewHeight;
    }
    return *this;
}

QString PrismBridge::takeOwnedString(char* rawPtr) const {
    if (!rawPtr) {
        return {};
    }
    QString s = QString::fromUtf8(rawPtr);
    prism_free_string(rawPtr);
    return s;
}

QJsonObject PrismBridge::takeOwnedJsonObject(char* rawPtr) const {
    if (!rawPtr) {
        return {};
    }
    QByteArray utf8(rawPtr);
    prism_free_string(rawPtr);

    QJsonParseError err{};
    QJsonDocument doc = QJsonDocument::fromJson(utf8, &err);
    if (err.error != QJsonParseError::NoError || !doc.isObject()) {
        return {};
    }
    return doc.object();
}

QString PrismBridge::takeLastError() const {
    if (!m_ctx) {
        return QStringLiteral("PrismViz 上下文未初始化");
    }
    return takeOwnedString(prism_take_last_error(m_ctx));
}

void PrismBridge::resizePreview(uint32_t width, uint32_t height) {
    if (!m_ctx || width == 0 || height == 0) {
        return;
    }
    m_previewWidth = width;
    m_previewHeight = height;
    prism_resize_preview(m_ctx, width, height);
}

QJsonObject PrismBridge::getSceneJson() const {
    if (!m_ctx) {
        return {};
    }
    return takeOwnedJsonObject(prism_get_scene_json(m_ctx));
}

bool PrismBridge::setSceneJson(const QJsonObject& scene) {
    if (!m_ctx || scene.isEmpty()) {
        return false;
    }
    const QByteArray payload = QJsonDocument(scene).toJson(QJsonDocument::Compact);
    return prism_set_scene_json(m_ctx, payload.constData());
}

QJsonObject PrismBridge::applyPreset(const QString& slug) {
    if (!m_ctx) {
        return {};
    }
    const QByteArray slugUtf8 = slug.toUtf8();
    return takeOwnedJsonObject(prism_apply_preset(m_ctx, slugUtf8.constData()));
}

QJsonObject PrismBridge::syncPalette() {
    if (!m_ctx) {
        return {};
    }
    return takeOwnedJsonObject(prism_sync_palette(m_ctx));
}

QImage PrismBridge::renderPresetThumb(const QString& slug, uint32_t width, uint32_t height) {
    if (!m_ctx || width == 0 || height == 0) {
        return {};
    }
    QImage img(static_cast<int>(width), static_cast<int>(height), QImage::Format_RGBA8888);
    if (img.isNull()) {
        return {};
    }
    const QByteArray slugUtf8 = slug.toUtf8();
    const uint32_t bytes = static_cast<uint32_t>(img.sizeInBytes());
    if (!prism_render_preset_thumb(m_ctx, slugUtf8.constData(), width, height, img.bits(), bytes)) {
        return {};
    }
    return img;
}

QJsonObject PrismBridge::loadAudio(const QString& path) {
    if (!m_ctx) {
        return {};
    }
    const QByteArray pathUtf8 = path.toUtf8();
    return takeOwnedJsonObject(prism_load_audio(m_ctx, pathUtf8.constData()));
}

QJsonObject PrismBridge::loadDemo() {
    if (!m_ctx) {
        return {};
    }
    return takeOwnedJsonObject(prism_load_demo(m_ctx));
}

QJsonObject PrismBridge::getTrackInfo() const {
    if (!m_ctx) {
        return {};
    }
    return takeOwnedJsonObject(prism_get_track_info_json(m_ctx));
}

bool PrismBridge::loadBackground(const QString& path) {
    if (!m_ctx) {
        return false;
    }
    const QByteArray pathUtf8 = path.toUtf8();
    return prism_load_background(m_ctx, pathUtf8.constData());
}

void PrismBridge::clearBackground() {
    if (!m_ctx) {
        return;
    }
    prism_clear_background(m_ctx);
}

QJsonObject PrismBridge::loadCover(const QString& path) {
    if (!m_ctx) {
        return {};
    }
    const QByteArray pathUtf8 = path.toUtf8();
    return takeOwnedJsonObject(prism_load_cover(m_ctx, pathUtf8.constData()));
}

QJsonObject PrismBridge::loadLyrics(const QString& path) {
    if (!m_ctx) {
        return {};
    }
    const QByteArray pathUtf8 = path.toUtf8();
    return takeOwnedJsonObject(prism_load_lyrics(m_ctx, pathUtf8.constData()));
}

QVector<float> PrismBridge::getWaveformPeaks(uint32_t numBins) const {
    if (!m_ctx || numBins == 0) {
        return {};
    }
    QVector<float> peaks(static_cast<qsizetype>(numBins), 0.0f);
    const uint32_t written = prism_get_waveform_peaks(m_ctx, numBins, peaks.data());
    peaks.resize(static_cast<qsizetype>(written));
    return peaks;
}

void PrismBridge::setPlaying(bool playing) {
    if (m_ctx) {
        prism_set_playing(m_ctx, playing);
    }
}

void PrismBridge::togglePlaying() {
    if (m_ctx) {
        prism_toggle_playing(m_ctx);
    }
}

void PrismBridge::seek(float timeSec) {
    if (m_ctx) {
        prism_seek(m_ctx, timeSec);
    }
}

void PrismBridge::setVolume(float volume) {
    if (m_ctx) {
        prism_set_volume(m_ctx, volume);
    }
}

bool PrismBridge::renderFrame(float dtSec, QImage& outImage, PrismTelemetry& outTelemetry) {
    if (!m_ctx || m_previewWidth == 0 || m_previewHeight == 0) {
        return false;
    }
    if (outImage.isNull()
        || outImage.format() != QImage::Format_RGBA8888
        || static_cast<uint32_t>(outImage.width()) != m_previewWidth
        || static_cast<uint32_t>(outImage.height()) != m_previewHeight) {
        outImage = QImage(
            static_cast<int>(m_previewWidth),
            static_cast<int>(m_previewHeight),
            QImage::Format_RGBA8888
        );
    }
    if (outImage.isNull()) {
        return false;
    }
    const uint32_t bytes = static_cast<uint32_t>(outImage.sizeInBytes());
    return prism_render_frame(m_ctx, dtSec, outImage.bits(), bytes, &outTelemetry);
}

bool PrismBridge::saveSnapshot(const QString& outputPath, uint32_t width, uint32_t height) {
    if (!m_ctx) {
        return false;
    }
    const QByteArray pathUtf8 = outputPath.toUtf8();
    return prism_save_snapshot(m_ctx, pathUtf8.constData(), width, height);
}

bool PrismBridge::startExport(const QJsonObject& settings) {
    if (!m_ctx) {
        return false;
    }
    const QByteArray payload = QJsonDocument(settings).toJson(QJsonDocument::Compact);
    return prism_export_video_start(m_ctx, payload.constData());
}

void PrismBridge::cancelExport() {
    if (m_ctx) {
        prism_export_video_cancel(m_ctx);
    }
}

PrismExportProgress PrismBridge::pollExport() const {
    if (!m_ctx) {
        return PrismExportProgress{false, 0, 0, false, false};
    }
    return prism_export_poll(m_ctx);
}

QString PrismBridge::exportStatusMessage() const {
    if (!m_ctx) {
        return {};
    }
    return takeOwnedString(prism_export_status_message(m_ctx));
}
