#pragma once

#include "PrismBridge.h"

#include <QElapsedTimer>
#include <QLabel>
#include <QMainWindow>
#include <QPushButton>
#include <QSlider>
#include <QTimer>

class PreviewWidget;
class WaveformTimeline;
class PresetLyricsPanel;
class InspectorPanel;

class MainWindow : public QMainWindow {
    Q_OBJECT
public:
    MainWindow(
        const QString& initialAudioPath = {},
        const QString& initialPresetSlug = {},
        QWidget* parent = nullptr
    );
    ~MainWindow() override = default;

    void refreshPresetThumbnails();
    void renderSingleTick(float dtSec = 1.0f / 60.0f);

public slots:
    void onOpenAudio();
    void onLoadBackground();
    void onClearBackground();
    void onLoadCover();
    void onLoadLyrics();
    void onOpenProject();
    void onSaveProject();
    void onSyncPalette();
    void onSaveSnapshot();
    void onExportVideo();
    void onCancelExport();
    void onApplyPreset(const QString& slug);
    void onSwitchAspect(int width, int height, const QString& label);

private:
    void buildToolBar();
    void buildCentralLayout();
    void buildShortcuts();
    void updateTrackUi(const QJsonObject& trackInfo);
    void updateTimecode(float currentSec, float durationSec);
    void setPlayingUi(bool playing);
    bool isTextInputFocused() const;
    void showBriefStatus(const QString& msg, int timeoutMs = 4000);
    void onFrameTick();

    PrismBridge m_bridge;
    QImage m_frameScratch;
    PrismTelemetry m_lastTelemetry{};

    PreviewWidget* m_preview = nullptr;
    WaveformTimeline* m_timeline = nullptr;
    PresetLyricsPanel* m_leftPanel = nullptr;
    InspectorPanel* m_inspector = nullptr;

    QPushButton* m_playBtn = nullptr;
    QLabel* m_timecodeLabel = nullptr;
    QSlider* m_volumeSlider = nullptr;
    QLabel* m_volumeLabel = nullptr;
    QLabel* m_statusTrackPill = nullptr;
    QLabel* m_statusExportPill = nullptr;

    QPushButton* m_aspect16x9Btn = nullptr;
    QPushButton* m_aspect9x16Btn = nullptr;
    QPushButton* m_aspect1x1Btn = nullptr;

    QTimer* m_frameTimer = nullptr;
    QElapsedTimer m_frameClock;
    float m_smoothedFps = 60.0f;
    float m_durationSec = 0.0f;
    float m_currentTimeSec = 0.0f;
    bool m_wasExportRunning = false;
    QString m_currentAudioPath;
};
