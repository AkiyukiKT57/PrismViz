#pragma once

#include <QCheckBox>
#include <QColor>
#include <QComboBox>
#include <QDoubleSpinBox>
#include <QJsonObject>
#include <QLabel>
#include <QLineEdit>
#include <QProgressBar>
#include <QPushButton>
#include <QSlider>
#include <QSpinBox>
#include <QTabWidget>
#include <QWidget>

class ParamSlider : public QWidget {
    Q_OBJECT
public:
    ParamSlider(
        const QString& label,
        double minVal,
        double maxVal,
        double step,
        double defaultVal,
        int decimals = 2,
        const QString& suffix = {},
        QWidget* parent = nullptr
    );

    double value() const noexcept { return m_value; }
    void setValue(double value, bool emitSignal = false);
    void setRangeAndDefault(double minVal, double maxVal, double defaultVal, int decimals = -1);
    void setLabelText(const QString& text);
    void setSuffix(const QString& suffix);

signals:
    void valueChanged(double value);

private:
    int valueToSlider(double v) const;
    double sliderToValue(int pos) const;

    QLabel* m_label = nullptr;
    QSlider* m_slider = nullptr;
    QDoubleSpinBox* m_spin = nullptr;
    QPushButton* m_resetBtn = nullptr;

    double m_min = 0.0;
    double m_max = 1.0;
    double m_step = 0.01;
    double m_default = 0.0;
    double m_value = 0.0;
    bool m_syncing = false;
};

class ColorSwatchButton : public QPushButton {
    Q_OBJECT
public:
    explicit ColorSwatchButton(const QString& label, QWidget* parent = nullptr);

    QColor color() const noexcept { return m_color; }
    void setColor(const QColor& c, bool emitSignal = false);
    void setRgbArray(const QJsonArray& arr);
    QJsonArray toRgbArray() const;

signals:
    void colorChanged(const QColor& c);

private:
    void updateSwatchStyle();

    QString m_label;
    QColor m_color{56, 189, 248};
};

class InspectorPanel : public QWidget {
    Q_OBJECT
public:
    explicit InspectorPanel(QWidget* parent = nullptr);

    void loadScene(const QJsonObject& scene);
    QJsonObject currentScene() const { return m_scene; }

    void setExportRange(float inSec, float outSec, bool active, float totalDurationSec);
    void setExportProgress(bool running, uint32_t current, uint32_t total, const QString& statusText);
    void focusExportTab();

    QJsonObject buildExportSettings(const QString& outputPath) const;
    QSize exportResolution() const;

signals:
    void sceneEdited(const QJsonObject& scene);
    void chooseBackgroundRequested();
    void clearBackgroundRequested();
    void syncPaletteRequested();
    void exportVideoRequested();
    void cancelExportRequested();
    void saveSnapshotRequested();

private:
    QWidget* buildStage3DTab();
    QWidget* buildBackgroundTab();
    QWidget* buildInfoLyricsTab();
    QWidget* buildSpectrumDspTab();
    QWidget* buildParticlesFxTab();
    QWidget* buildExportTab();

    QWidget* makeScrollPage(QWidget* inner);
    void commitEdit();
    void updateExportControlsState(bool resetDefaultQuality = false);

    QTabWidget* m_tabs = nullptr;
    QJsonObject m_scene;
    bool m_syncing = false;

    float m_rangeInSec = 0.0f;
    float m_rangeOutSec = 0.0f;
    bool m_rangeActive = false;
    float m_totalDurationSec = 0.0f;

    // Tab 1: 3D载体
    QCheckBox* m_s3dEnabled = nullptr;
    QComboBox* m_s3dStyle = nullptr;
    ParamSlider* m_s3dPosX = nullptr;
    ParamSlider* m_s3dPosY = nullptr;
    ParamSlider* m_s3dScale = nullptr;
    ParamSlider* m_s3dYaw = nullptr;
    ParamSlider* m_s3dPitch = nullptr;
    ParamSlider* m_s3dRoll = nullptr;
    ParamSlider* m_s3dThickness = nullptr;
    ParamSlider* m_s3dCornerRadius = nullptr;
    ParamSlider* m_s3dIor = nullptr;
    ParamSlider* m_s3dFrosted = nullptr;
    ParamSlider* m_s3dRimGlow = nullptr;
    ParamSlider* m_s3dSpecular = nullptr;
    ParamSlider* m_s3dFloatAmp = nullptr;
    ParamSlider* m_s3dFloatSway = nullptr;
    ParamSlider* m_s3dBeatBounce = nullptr;
    ParamSlider* m_s3dFloorRefl = nullptr;
    ParamSlider* m_s3dFloorOffset = nullptr;
    ParamSlider* m_s3dDiscExtrude = nullptr;
    ParamSlider* m_s3dDiscRpm = nullptr;
    ColorSwatchButton* m_s3dTint = nullptr;

    // Tab 2: 背景
    QComboBox* m_bgMode = nullptr;
    QComboBox* m_bgFitMode = nullptr;
    ParamSlider* m_bgAmbientFeather = nullptr;
    ParamSlider* m_bgAmbientGlow = nullptr;
    ParamSlider* m_bgBlur = nullptr;
    ParamSlider* m_bgBrightness = nullptr;
    ParamSlider* m_bgSaturation = nullptr;
    ParamSlider* m_bgBeatZoom = nullptr;
    ParamSlider* m_bgDriftSpeed = nullptr;

    // Tab 3: 信息歌词
    QCheckBox* m_infoEnabled = nullptr;
    QComboBox* m_infoLayout = nullptr;
    QCheckBox* m_infoGlassBg = nullptr;
    ParamSlider* m_infoGlassOpacity = nullptr;
    QCheckBox* m_infoShowTitle = nullptr;
    QCheckBox* m_infoShowArtist = nullptr;
    QCheckBox* m_infoShowAlbum = nullptr;
    QCheckBox* m_infoShowBadge = nullptr;
    QCheckBox* m_infoShowProgress = nullptr;
    QCheckBox* m_infoShowLyrics = nullptr;
    QCheckBox* m_infoKaraoke = nullptr;
    QCheckBox* m_infoTranslation = nullptr;
    ParamSlider* m_infoLyricOffset = nullptr;
    QLineEdit* m_infoTitleOverride = nullptr;
    QLineEdit* m_infoArtistOverride = nullptr;
    QLineEdit* m_infoAlbumOverride = nullptr;
    QLineEdit* m_infoBadgeOverride = nullptr;
    ColorSwatchButton* m_infoAccent = nullptr;
    ColorSwatchButton* m_infoText = nullptr;

    // Tab 4: 频谱均衡
    QCheckBox* m_specEnabled = nullptr;
    QCheckBox* m_specMiniWave = nullptr;
    QComboBox* m_specLayout = nullptr;
    QComboBox* m_specStyle = nullptr;
    ParamSlider* m_specBarCount = nullptr;
    ParamSlider* m_specBarWidth = nullptr;
    ParamSlider* m_specHeightScale = nullptr;
    ParamSlider* m_specGlow = nullptr;
    ParamSlider* m_specOpacity = nullptr;
    ParamSlider* m_specPolySides = nullptr;
    ParamSlider* m_specRotSpeed = nullptr;
    ColorSwatchButton* m_specColorFrom = nullptr;
    ColorSwatchButton* m_specColorTo = nullptr;

    ParamSlider* m_dspGain = nullptr;
    ParamSlider* m_dspSmooth = nullptr;
    QCheckBox* m_dspMirror = nullptr;
    QComboBox* m_dspBeatMode = nullptr;
    ParamSlider* m_dspKickSens = nullptr;
    ParamSlider* m_dspAutoLevel = nullptr;
    ParamSlider* m_dspTransientBeat = nullptr;
    ParamSlider* m_dspBeatSmooth = nullptr;
    ParamSlider* m_dspEqLow = nullptr;
    ParamSlider* m_dspEqMid = nullptr;
    ParamSlider* m_dspEqHigh = nullptr;

    QCheckBox* m_metersVu = nullptr;
    QCheckBox* m_metersLissajous = nullptr;

    // Tab 5: 粒子特效
    QCheckBox* m_partEnabled = nullptr;
    ParamSlider* m_partCount = nullptr;
    ParamSlider* m_partDepth3d = nullptr;
    ParamSlider* m_partSpeed = nullptr;
    ParamSlider* m_partBeatBoost = nullptr;
    ParamSlider* m_partVortex = nullptr;
    ParamSlider* m_partSize = nullptr;
    ParamSlider* m_partTrail = nullptr;
    ParamSlider* m_partOpacity = nullptr;
    ColorSwatchButton* m_partColorFrom = nullptr;
    ColorSwatchButton* m_partColorTo = nullptr;

    ParamSlider* m_fxBloomStrength = nullptr;
    ParamSlider* m_fxBloomThreshold = nullptr;
    ParamSlider* m_fxRgbSplit = nullptr;
    ParamSlider* m_fxRgbBeat = nullptr;
    ParamSlider* m_fxMotionBlur = nullptr;
    QComboBox* m_fxMirrorMode = nullptr;
    ParamSlider* m_fxVignette = nullptr;
    ParamSlider* m_fxFilmGrain = nullptr;
    ParamSlider* m_fxExposure = nullptr;

    // Tab 6: 导出
    QSpinBox* m_expWidth = nullptr;
    QSpinBox* m_expHeight = nullptr;
    QSpinBox* m_expFps = nullptr;
    QComboBox* m_expCodec = nullptr;
    QComboBox* m_expRateControl = nullptr;
    QLabel* m_expQualityLabel = nullptr;
    QSpinBox* m_expQuality = nullptr;
    QLabel* m_expBitrateLabel = nullptr;
    QSpinBox* m_expBitrate = nullptr;
    QLabel* m_expAv1PresetLabel = nullptr;
    QSpinBox* m_expAv1Preset = nullptr;
    QComboBox* m_expAudioMode = nullptr;
    QCheckBox* m_expUseRange = nullptr;
    QLabel* m_expRangeInfo = nullptr;
    QPushButton* m_expStartBtn = nullptr;
    QPushButton* m_expCancelBtn = nullptr;
    QPushButton* m_expSnapBtn = nullptr;
    QProgressBar* m_expProgress = nullptr;
    QLabel* m_expStatus = nullptr;
};
