#pragma once

#include <QImage>
#include <QJsonObject>
#include <QString>
#include <QVector>
#include <cstdint>

extern "C" {
#include "prism_ffi.h"
}

class PrismBridge {
public:
    PrismBridge(uint32_t previewWidth = 1280, uint32_t previewHeight = 720);
    ~PrismBridge();

    PrismBridge(const PrismBridge&) = delete;
    PrismBridge& operator=(const PrismBridge&) = delete;

    PrismBridge(PrismBridge&& other) noexcept;
    PrismBridge& operator=(PrismBridge&& other) noexcept;

    bool isValid() const noexcept { return m_ctx != nullptr; }
    uint32_t previewWidth() const noexcept { return m_previewWidth; }
    uint32_t previewHeight() const noexcept { return m_previewHeight; }

    QString takeLastError() const;
    void resizePreview(uint32_t width, uint32_t height);

    QJsonObject getSceneJson() const;
    bool setSceneJson(const QJsonObject& scene);

    QJsonObject applyPreset(const QString& slug);
    QJsonObject syncPalette();
    QImage renderPresetThumb(const QString& slug, uint32_t width, uint32_t height);

    QJsonObject loadAudio(const QString& path);
    QJsonObject loadDemo();
    QJsonObject getTrackInfo() const;

    bool loadBackground(const QString& path);
    void clearBackground();
    QJsonObject loadCover(const QString& path);
    QJsonObject loadLyrics(const QString& path);

    QVector<float> getWaveformPeaks(uint32_t numBins) const;

    void setPlaying(bool playing);
    void togglePlaying();
    void seek(float timeSec);
    void setVolume(float volume);

    bool renderFrame(float dtSec, QImage& outImage, PrismTelemetry& outTelemetry);
    bool saveSnapshot(const QString& outputPath, uint32_t width, uint32_t height);

    bool startExport(const QJsonObject& settings);
    void cancelExport();
    PrismExportProgress pollExport() const;
    QString exportStatusMessage() const;

private:
    QJsonObject takeOwnedJsonObject(char* rawPtr) const;
    QString takeOwnedString(char* rawPtr) const;

    PrismContext* m_ctx = nullptr;
    uint32_t m_previewWidth = 1280;
    uint32_t m_previewHeight = 720;
};
