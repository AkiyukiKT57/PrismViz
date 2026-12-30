#pragma once

#include "PresetThumbProvider.h"
#include "PrismBridge.h"
#include "PrismViewportItem.h"

#include <QColor>
#include <QElapsedTimer>
#include <QImage>
#include <QJsonObject>
#include <QObject>
#include <QPointer>
#include <QString>
#include <QTimer>
#include <QVariant>
#include <QVariantList>
#include <QVariantMap>

class PrismController : public QObject {
    Q_OBJECT

    // Playback & telemetry
    Q_PROPERTY(bool playing READ playing NOTIFY telemetryChanged)
    Q_PROPERTY(double currentTimeSec READ currentTimeSec NOTIFY telemetryChanged)
    Q_PROPERTY(double durationSec READ durationSec NOTIFY trackChanged)
    Q_PROPERTY(double volume READ volume WRITE setVolume NOTIFY volumeChanged)
    Q_PROPERTY(double beat READ beat NOTIFY telemetryChanged)
    Q_PROPERTY(double bass READ bass NOTIFY telemetryChanged)
    Q_PROPERTY(double mid READ mid NOTIFY telemetryChanged)
    Q_PROPERTY(double treble READ treble NOTIFY telemetryChanged)
    Q_PROPERTY(double agcGain READ agcGain NOTIFY telemetryChanged)
    Q_PROPERTY(double vuLeft READ vuLeft NOTIFY telemetryChanged)
    Q_PROPERTY(double vuRight READ vuRight NOTIFY telemetryChanged)
    Q_PROPERTY(double fps READ fps NOTIFY telemetryChanged)
    Q_PROPERTY(int activeLyricIndex READ activeLyricIndex NOTIFY activeLyricIndexChanged)

    // Preview geometry
    Q_PROPERTY(int previewWidth READ previewWidth NOTIFY previewGeometryChanged)
    Q_PROPERTY(int previewHeight READ previewHeight NOTIFY previewGeometryChanged)
    Q_PROPERTY(QString aspectLabel READ aspectLabel NOTIFY previewGeometryChanged)

    // Scene & presets
    Q_PROPERTY(int sceneRevision READ sceneRevision NOTIFY sceneRevisionChanged)
    Q_PROPERTY(int thumbRevision READ thumbRevision NOTIFY thumbRevisionChanged)
    Q_PROPERTY(QString activePreset READ activePreset NOTIFY activePresetChanged)
    Q_PROPERTY(QVariantList presetsModel READ presetsModel CONSTANT)

    // Track & lyrics & waveform
    Q_PROPERTY(QString trackTitle READ trackTitle NOTIFY trackChanged)
    Q_PROPERTY(QString trackArtist READ trackArtist NOTIFY trackChanged)
    Q_PROPERTY(QString trackAlbum READ trackAlbum NOTIFY trackChanged)
    Q_PROPERTY(QString formatBadge READ formatBadge NOTIFY trackChanged)
    Q_PROPERTY(QString currentAudioPath READ currentAudioPath NOTIFY trackChanged)
    Q_PROPERTY(QVariantList lyricsModel READ lyricsModel NOTIFY trackChanged)
    Q_PROPERTY(QVariantList waveformPeaks READ waveformPeaks NOTIFY trackChanged)

    // Export In/Out range
    Q_PROPERTY(double rangeInSec READ rangeInSec NOTIFY rangeChanged)
    Q_PROPERTY(double rangeOutSec READ rangeOutSec NOTIFY rangeChanged)
    Q_PROPERTY(bool rangeActive READ rangeActive NOTIFY rangeChanged)

    // Export progress & inline status banner
    Q_PROPERTY(bool exportRunning READ exportRunning NOTIFY exportChanged)
    Q_PROPERTY(bool exportCancelling READ exportCancelling NOTIFY exportChanged)
    Q_PROPERTY(int exportCurrentFrame READ exportCurrentFrame NOTIFY exportChanged)
    Q_PROPERTY(int exportTotalFrames READ exportTotalFrames NOTIFY exportChanged)
    Q_PROPERTY(double exportProgressRatio READ exportProgressRatio NOTIFY exportChanged)
    Q_PROPERTY(QString exportStatusText READ exportStatusText NOTIFY exportChanged)

    Q_PROPERTY(bool bannerVisible READ bannerVisible NOTIFY bannerChanged)
    Q_PROPERTY(QString bannerText READ bannerText NOTIFY bannerChanged)
    Q_PROPERTY(int bannerType READ bannerType NOTIFY bannerChanged)

    // KDE Color Scheme switcher
    Q_PROPERTY(QVariantList colorSchemesModel READ colorSchemesModel CONSTANT)
    Q_PROPERTY(QString activeColorSchemeId READ activeColorSchemeId NOTIFY colorSchemeChanged)

public:
    explicit PrismController(
        PresetThumbProvider* thumbProvider,
        const QString& initialAudioPath = {},
        const QString& initialPresetSlug = {},
        QObject* parent = nullptr
    );
    ~PrismController() override = default;

    Q_INVOKABLE void attachViewport(PrismViewportItem* viewport);

    // Getters
    bool playing() const { return m_playing; }
    double currentTimeSec() const { return m_currentTimeSec; }
    double durationSec() const { return m_durationSec; }
    double volume() const { return m_volume; }
    double beat() const { return m_beat; }
    double bass() const { return m_bass; }
    double mid() const { return m_mid; }
    double treble() const { return m_treble; }
    double agcGain() const { return m_agcGain; }
    double vuLeft() const { return m_vuLeft; }
    double vuRight() const { return m_vuRight; }
    double fps() const { return m_fps; }
    int activeLyricIndex() const { return m_activeLyricIndex; }

    int previewWidth() const { return static_cast<int>(m_bridge.previewWidth()); }
    int previewHeight() const { return static_cast<int>(m_bridge.previewHeight()); }
    QString aspectLabel() const { return m_aspectLabel; }

    int sceneRevision() const { return m_sceneRevision; }
    int thumbRevision() const { return m_thumbRevision; }
    QString activePreset() const { return m_activePreset; }
    QVariantList presetsModel() const { return m_presetsModel; }

    QString trackTitle() const { return m_trackTitle; }
    QString trackArtist() const { return m_trackArtist; }
    QString trackAlbum() const { return m_trackAlbum; }
    QString formatBadge() const { return m_formatBadge; }
    QString currentAudioPath() const { return m_currentAudioPath; }
    QVariantList lyricsModel() const { return m_lyricsModel; }
    QVariantList waveformPeaks() const { return m_waveformPeaks; }

    double rangeInSec() const { return m_rangeInSec; }
    double rangeOutSec() const { return m_rangeOutSec; }
    bool rangeActive() const { return m_rangeActive; }

    bool exportRunning() const { return m_exportRunning; }
    bool exportCancelling() const { return m_exportCancelling; }
    int exportCurrentFrame() const { return m_exportCurrentFrame; }
    int exportTotalFrames() const { return m_exportTotalFrames; }
    double exportProgressRatio() const;
    QString exportStatusText() const { return m_exportStatusText; }

    bool bannerVisible() const { return m_bannerVisible; }
    QString bannerText() const { return m_bannerText; }
    int bannerType() const { return m_bannerType; }

    QVariantList colorSchemesModel() const { return m_colorSchemesModel; }
    QString activeColorSchemeId() const { return m_activeColorSchemeId; }

    // Scene JSON parameter accessors (no binding loops)
    Q_INVOKABLE QVariant getParam(const QString& section, const QString& key, const QVariant& fallback = {}) const;
    Q_INVOKABLE double getArrayParam(const QString& section, const QString& key, int index, double fallback = 0.0) const;
    Q_INVOKABLE QColor getColorParam(const QString& section, const QString& key, const QColor& fallback = Qt::white) const;

    Q_INVOKABLE void setParam(const QString& section, const QString& key, const QVariant& value);
    Q_INVOKABLE void setArrayParam(const QString& section, const QString& key, int index, double value);
    Q_INVOKABLE void setColorParam(const QString& section, const QString& key, const QColor& color);

    // Preset & scene operations
    Q_INVOKABLE void applyPreset(const QString& slug);
    Q_INVOKABLE void syncPalette();
    Q_INVOKABLE void switchAspect(int width, int height, const QString& label);

    // Playback transport
    Q_INVOKABLE void togglePlaying();
    Q_INVOKABLE void setPlaying(bool play);
    Q_INVOKABLE void seek(double timeSec);
    Q_INVOKABLE void seekDelta(double deltaSec);
    Q_INVOKABLE void setVolume(double volume);

    // In/Out export range
    Q_INVOKABLE void setRangeInAtCurrent();
    Q_INVOKABLE void setRangeOutAtCurrent();
    Q_INVOKABLE void clearRange();
    Q_INVOKABLE void updateRange(double inSec, double outSec, bool active);

    // Native KDE file dialogs & I/O
    Q_INVOKABLE void openAudioDialog();
    Q_INVOKABLE void loadBackgroundDialog();
    Q_INVOKABLE void clearBackground();
    Q_INVOKABLE void loadCoverDialog();
    Q_INVOKABLE void loadLyricsDialog();
    Q_INVOKABLE void openProjectDialog();
    Q_INVOKABLE void saveProjectDialog();
    Q_INVOKABLE void saveSnapshotDialog(int width, int height);
    Q_INVOKABLE void startExportDialog(const QVariantMap& settings);
    Q_INVOKABLE void cancelExport();

    // Color scheme switcher (KColorSchemeManager)
    Q_INVOKABLE void activateColorScheme(const QString& schemeId);

    // Helpers
    Q_INVOKABLE QString formatTime(double sec) const;
    Q_INVOKABLE void dismissBanner();

    // Synchronous tick for screenshot capture
    void renderImmediateFrame(float dtSec = 0.016f);

signals:
    void telemetryChanged();
    void activeLyricIndexChanged();
    void volumeChanged();
    void previewGeometryChanged();
    void sceneRevisionChanged();
    void thumbRevisionChanged();
    void activePresetChanged();
    void trackChanged();
    void rangeChanged();
    void exportChanged();
    void bannerChanged();
    void colorSchemeChanged();

private slots:
    void onFrameTick();

private:
    void buildPresetsCatalog();
    void buildColorSchemesCatalog();
    void refreshPresetThumbnails();
    void updateTrackState(const QJsonObject& trackInfo);
    void pushSceneToEngine();
    void showBanner(const QString& text, int type = 0, int autoHideMs = 4500);
    QString defaultBrowseDir() const;

    PrismBridge m_bridge;
    PresetThumbProvider* m_thumbProvider = nullptr;
    QPointer<PrismViewportItem> m_viewport;

    QTimer m_frameTimer;
    QTimer m_bannerTimer;
    QElapsedTimer m_frameClock;
    QImage m_frameBuffer;

    QJsonObject m_scene;
    int m_sceneRevision = 0;
    int m_thumbRevision = 0;
    QString m_activePreset = QStringLiteral("glass");
    QVariantList m_presetsModel;

    // Telemetry
    bool m_playing = true;
    double m_currentTimeSec = 0.0;
    double m_durationSec = 24.0;
    double m_volume = 0.85;
    double m_beat = 0.0;
    double m_bass = 0.0;
    double m_mid = 0.0;
    double m_treble = 0.0;
    double m_agcGain = 1.0;
    double m_vuLeft = 0.0;
    double m_vuRight = 0.0;
    double m_fps = 60.0;
    int m_activeLyricIndex = -1;
    QString m_aspectLabel = QStringLiteral("16:9");

    // Track
    QString m_trackTitle = QStringLiteral("演示音频");
    QString m_trackArtist = QStringLiteral("PrismViz");
    QString m_trackAlbum;
    QString m_formatBadge = QStringLiteral("DEMO · 48kHz");
    QString m_currentAudioPath;
    QVariantList m_lyricsModel;
    QVariantList m_waveformPeaks;

    // Range
    double m_rangeInSec = 0.0;
    double m_rangeOutSec = 0.0;
    bool m_rangeActive = false;

    // Export
    bool m_exportRunning = false;
    bool m_exportCancelling = false;
    bool m_wasExportRunning = false;
    int m_exportCurrentFrame = 0;
    int m_exportTotalFrames = 0;
    QString m_exportStatusText = QStringLiteral("就绪");

    // Inline banner
    bool m_bannerVisible = false;
    QString m_bannerText;
    int m_bannerType = 0;

    // KDE Color Schemes
    QVariantList m_colorSchemesModel;
    QString m_activeColorSchemeId;
};
