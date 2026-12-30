#include "InspectorPanel.h"
#include "WaveformTimeline.h"

#include <QColorDialog>
#include <QFormLayout>
#include <QFrame>
#include <QGridLayout>
#include <QHBoxLayout>
#include <QJsonArray>
#include <QScrollArea>
#include <QTabBar>
#include <QVBoxLayout>
#include <algorithm>
#include <cmath>

namespace {

QFrame* makeSectionCard(const QString& title, QVBoxLayout*& outBody, QWidget* parent = nullptr) {
    auto* frame = new QFrame(parent);
    frame->setObjectName(QStringLiteral("sectionBox"));
    auto* lay = new QVBoxLayout(frame);
    lay->setContentsMargins(10, 8, 10, 9);
    lay->setSpacing(6);

    auto* titleLbl = new QLabel(title, frame);
    titleLbl->setObjectName(QStringLiteral("sectionTitle"));
    lay->addWidget(titleLbl);

    outBody = lay;
    return frame;
}

QColor rgbArrayToColor(const QJsonArray& arr, const QColor& fallback = QColor(56, 189, 248)) {
    if (arr.size() < 3) {
        return fallback;
    }
    const int r = std::clamp(static_cast<int>(std::lround(arr[0].toDouble() * 255.0)), 0, 255);
    const int g = std::clamp(static_cast<int>(std::lround(arr[1].toDouble() * 255.0)), 0, 255);
    const int b = std::clamp(static_cast<int>(std::lround(arr[2].toDouble() * 255.0)), 0, 255);
    return QColor(r, g, b);
}

void setComboByData(QComboBox* combo, const QString& data) {
    const int idx = combo->findData(data);
    if (idx >= 0) {
        combo->setCurrentIndex(idx);
    }
}

void setObjFloat(QJsonObject& obj, const QString& key, double val) {
    obj[key] = val;
}

void setObjInt(QJsonObject& obj, const QString& key, int val) {
    obj[key] = val;
}

int defaultQualityForCodec(const QString& codec) {
    if (codec == QLatin1String("H264Nvenc")) return 19;
    if (codec == QLatin1String("HevcNvenc")) return 21;
    if (codec == QLatin1String("Av1Nvenc"))  return 24;
    if (codec == QLatin1String("LibSvtAv1")) return 26;
    if (codec == QLatin1String("LibAomAv1")) return 28;
    if (codec == QLatin1String("LibX264"))   return 18;
    if (codec == QLatin1String("LibX265"))   return 20;
    return 0;
}

std::pair<int, int> qualityRangeForCodec(const QString& codec) {
    if (codec == QLatin1String("Av1Nvenc") || codec == QLatin1String("LibSvtAv1") || codec == QLatin1String("LibAomAv1")) {
        return {0, 63};
    }
    if (codec == QLatin1String("H264Nvenc") || codec == QLatin1String("HevcNvenc")) {
        return {1, 51};
    }
    if (codec == QLatin1String("LibX264") || codec == QLatin1String("LibX265")) {
        return {0, 51};
    }
    return {0, 0};
}

} // namespace

// ============================================================================
// ParamSlider
// ============================================================================

ParamSlider::ParamSlider(
    const QString& label,
    double minVal,
    double maxVal,
    double step,
    double defaultVal,
    int decimals,
    const QString& suffix,
    QWidget* parent
)
    : QWidget(parent),
      m_min(minVal),
      m_max(maxVal),
      m_step(step > 0.0 ? step : 0.01),
      m_default(defaultVal),
      m_value(defaultVal) {
    auto* root = new QVBoxLayout(this);
    root->setContentsMargins(0, 1, 0, 1);
    root->setSpacing(2);

    auto* topRow = new QHBoxLayout();
    topRow->setContentsMargins(0, 0, 0, 0);
    topRow->setSpacing(4);

    m_label = new QLabel(label, this);
    m_label->setStyleSheet(QStringLiteral("color: #cfd8ec; font-size: 11.8px;"));
    topRow->addWidget(m_label, 1);

    m_spin = new QDoubleSpinBox(this);
    m_spin->setRange(minVal, maxVal);
    m_spin->setSingleStep(m_step);
    m_spin->setDecimals(decimals);
    m_spin->setSuffix(suffix);
    m_spin->setFixedWidth(decimals == 0 ? 64 : 74);
    m_spin->setButtonSymbols(QAbstractSpinBox::NoButtons);
    m_spin->setAlignment(Qt::AlignRight | Qt::AlignVCenter);
    m_spin->setValue(defaultVal);
    topRow->addWidget(m_spin);

    m_resetBtn = new QPushButton(QStringLiteral("↺"), this);
    m_resetBtn->setObjectName(QStringLiteral("resetBtn"));
    m_resetBtn->setToolTip(QStringLiteral("重置为默认值"));
    m_resetBtn->setCursor(Qt::PointingHandCursor);
    topRow->addWidget(m_resetBtn);

    root->addLayout(topRow);

    m_slider = new QSlider(Qt::Horizontal, this);
    m_slider->setRange(0, 1000);
    m_slider->setValue(valueToSlider(defaultVal));
    m_slider->setFocusPolicy(Qt::StrongFocus);
    root->addWidget(m_slider);

    connect(m_slider, &QSlider::valueChanged, this, [this](int pos) {
        if (m_syncing) return;
        m_syncing = true;
        double v = sliderToValue(pos);
        // Snap gently to step
        v = std::round(v / m_step) * m_step;
        v = std::clamp(v, m_min, m_max);
        m_value = v;
        m_spin->setValue(v);
        m_syncing = false;
        emit valueChanged(m_value);
    });

    connect(m_spin, QOverload<double>::of(&QDoubleSpinBox::valueChanged), this, [this](double v) {
        if (m_syncing) return;
        m_syncing = true;
        m_value = std::clamp(v, m_min, m_max);
        m_slider->setValue(valueToSlider(m_value));
        m_syncing = false;
        emit valueChanged(m_value);
    });

    connect(m_resetBtn, &QPushButton::clicked, this, [this]() {
        setValue(m_default, true);
    });
}

int ParamSlider::valueToSlider(double v) const {
    if (m_max <= m_min) return 0;
    const double norm = std::clamp((v - m_min) / (m_max - m_min), 0.0, 1.0);
    return static_cast<int>(std::lround(norm * 1000.0));
}

double ParamSlider::sliderToValue(int pos) const {
    const double norm = std::clamp(static_cast<double>(pos) / 1000.0, 0.0, 1.0);
    return m_min + norm * (m_max - m_min);
}

void ParamSlider::setValue(double value, bool emitSignal) {
    m_syncing = true;
    m_value = std::clamp(value, m_min, m_max);
    m_spin->blockSignals(true);
    m_slider->blockSignals(true);
    m_spin->setValue(m_value);
    m_slider->setValue(valueToSlider(m_value));
    m_spin->blockSignals(false);
    m_slider->blockSignals(false);
    m_syncing = false;
    if (emitSignal) {
        emit valueChanged(m_value);
    }
}

void ParamSlider::setRangeAndDefault(double minVal, double maxVal, double defaultVal, int decimals) {
    m_min = minVal;
    m_max = maxVal;
    m_default = defaultVal;
    m_syncing = true;
    m_spin->setRange(minVal, maxVal);
    if (decimals >= 0) {
        m_spin->setDecimals(decimals);
    }
    m_value = std::clamp(m_value, m_min, m_max);
    m_spin->setValue(m_value);
    m_slider->setValue(valueToSlider(m_value));
    m_syncing = false;
}

void ParamSlider::setLabelText(const QString& text) {
    m_label->setText(text);
}

void ParamSlider::setSuffix(const QString& suffix) {
    m_spin->setSuffix(suffix);
}

// ============================================================================
// ColorSwatchButton
// ============================================================================

ColorSwatchButton::ColorSwatchButton(const QString& label, QWidget* parent)
    : QPushButton(parent), m_label(label) {
    setCursor(Qt::PointingHandCursor);
    setMinimumHeight(28);
    updateSwatchStyle();
    connect(this, &QPushButton::clicked, this, [this]() {
        const QColor picked = QColorDialog::getColor(m_color, this, QStringLiteral("选择颜色 · %1").arg(m_label));
        if (picked.isValid()) {
            setColor(picked, true);
        }
    });
}

void ColorSwatchButton::setColor(const QColor& c, bool emitSignal) {
    if (!c.isValid()) return;
    m_color = c;
    updateSwatchStyle();
    if (emitSignal) {
        emit colorChanged(m_color);
    }
}

void ColorSwatchButton::setRgbArray(const QJsonArray& arr) {
    setColor(rgbArrayToColor(arr, m_color), false);
}

QJsonArray ColorSwatchButton::toRgbArray() const {
    return QJsonArray{
        static_cast<double>(m_color.redF()),
        static_cast<double>(m_color.greenF()),
        static_cast<double>(m_color.blueF()),
    };
}

void ColorSwatchButton::updateSwatchStyle() {
    const int luma = (m_color.red() * 299 + m_color.green() * 587 + m_color.blue() * 114) / 1000;
    const QString textHex = (luma > 150) ? QStringLiteral("#0f1117") : QStringLiteral("#f8fafc");
    setText(QStringLiteral("%1  %2").arg(m_label, m_color.name().toUpper()));
    setStyleSheet(QStringLiteral(
        "QPushButton {"
        "  background-color: %1;"
        "  color: %2;"
        "  border: 1px solid rgba(255,255,255,0.28);"
        "  border-radius: 6px;"
        "  padding: 4px 10px;"
        "  font-weight: 700;"
        "  font-size: 11px;"
        "}"
        "QPushButton:hover {"
        "  border: 1px solid #ffffff;"
        "}"
    ).arg(m_color.name(), textHex));
}

// ============================================================================
// InspectorPanel
// ============================================================================

InspectorPanel::InspectorPanel(QWidget* parent)
    : QWidget(parent) {
    setObjectName(QStringLiteral("sidePanel"));
    setMinimumWidth(310);

    auto* root = new QVBoxLayout(this);
    root->setContentsMargins(0, 0, 0, 0);
    root->setSpacing(0);

    m_tabs = new QTabWidget(this);
    m_tabs->setDocumentMode(true);
    m_tabs->setUsesScrollButtons(false);
    m_tabs->tabBar()->setExpanding(true);
    m_tabs->addTab(makeScrollPage(buildStage3DTab()),     QStringLiteral("3D载体"));
    m_tabs->addTab(makeScrollPage(buildBackgroundTab()),  QStringLiteral("背景"));
    m_tabs->addTab(makeScrollPage(buildInfoLyricsTab()),  QStringLiteral("歌词"));
    m_tabs->addTab(makeScrollPage(buildSpectrumDspTab()), QStringLiteral("频谱"));
    m_tabs->addTab(makeScrollPage(buildParticlesFxTab()), QStringLiteral("特效"));
    m_tabs->addTab(makeScrollPage(buildExportTab()),      QStringLiteral("导出"));

    root->addWidget(m_tabs);
    updateExportControlsState(false);
}

QWidget* InspectorPanel::makeScrollPage(QWidget* inner) {
    auto* scroll = new QScrollArea(this);
    scroll->setWidgetResizable(true);
    scroll->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    scroll->setWidget(inner);
    return scroll;
}

void InspectorPanel::commitEdit() {
    if (m_syncing || m_scene.isEmpty()) {
        return;
    }

    // ---- stage3d ----
    {
        QJsonObject s = m_scene.value(QStringLiteral("stage3d")).toObject();
        s[QStringLiteral("enabled")] = m_s3dEnabled->isChecked();
        s[QStringLiteral("style")] = m_s3dStyle->currentData().toString();
        s[QStringLiteral("position")] = QJsonArray{m_s3dPosX->value(), m_s3dPosY->value()};
        setObjFloat(s, QStringLiteral("scale"), m_s3dScale->value());
        setObjFloat(s, QStringLiteral("yaw_deg"), m_s3dYaw->value());
        setObjFloat(s, QStringLiteral("pitch_deg"), m_s3dPitch->value());
        setObjFloat(s, QStringLiteral("roll_deg"), m_s3dRoll->value());
        setObjFloat(s, QStringLiteral("slab_thickness"), m_s3dThickness->value());
        setObjFloat(s, QStringLiteral("corner_radius"), m_s3dCornerRadius->value());
        setObjFloat(s, QStringLiteral("glass_ior"), m_s3dIor->value());
        setObjFloat(s, QStringLiteral("glass_frosted"), m_s3dFrosted->value());
        setObjFloat(s, QStringLiteral("rim_glow"), m_s3dRimGlow->value());
        setObjFloat(s, QStringLiteral("specular_sweep"), m_s3dSpecular->value());
        setObjFloat(s, QStringLiteral("float_amp"), m_s3dFloatAmp->value());
        setObjFloat(s, QStringLiteral("float_sway_deg"), m_s3dFloatSway->value());
        setObjFloat(s, QStringLiteral("beat_bounce"), m_s3dBeatBounce->value());
        setObjFloat(s, QStringLiteral("floor_reflection"), m_s3dFloorRefl->value());
        setObjFloat(s, QStringLiteral("floor_offset"), m_s3dFloorOffset->value());
        setObjFloat(s, QStringLiteral("disc_extrude"), m_s3dDiscExtrude->value());
        setObjFloat(s, QStringLiteral("disc_rpm"), m_s3dDiscRpm->value());
        s[QStringLiteral("glass_tint")] = m_s3dTint->toRgbArray();
        m_scene[QStringLiteral("stage3d")] = s;
    }

    // ---- background ----
    {
        QJsonObject bg = m_scene.value(QStringLiteral("background")).toObject();
        bg[QStringLiteral("mode")] = m_bgMode->currentData().toString();
        bg[QStringLiteral("fit_mode")] = m_bgFitMode->currentData().toString();
        setObjFloat(bg, QStringLiteral("ambient_feather"), m_bgAmbientFeather->value());
        setObjFloat(bg, QStringLiteral("ambient_glow"), m_bgAmbientGlow->value());
        setObjFloat(bg, QStringLiteral("blur"), m_bgBlur->value());
        setObjFloat(bg, QStringLiteral("brightness"), m_bgBrightness->value());
        setObjFloat(bg, QStringLiteral("saturation"), m_bgSaturation->value());
        setObjFloat(bg, QStringLiteral("beat_zoom"), m_bgBeatZoom->value());
        setObjFloat(bg, QStringLiteral("drift_speed"), m_bgDriftSpeed->value());
        m_scene[QStringLiteral("background")] = bg;
    }

    // ---- info_panel ----
    {
        QJsonObject info = m_scene.value(QStringLiteral("info_panel")).toObject();
        info[QStringLiteral("enabled")] = m_infoEnabled->isChecked();
        info[QStringLiteral("layout")] = m_infoLayout->currentData().toString();
        info[QStringLiteral("glass_card_bg")] = m_infoGlassBg->isChecked();
        setObjFloat(info, QStringLiteral("glass_opacity"), m_infoGlassOpacity->value());
        info[QStringLiteral("show_title")] = m_infoShowTitle->isChecked();
        info[QStringLiteral("show_artist")] = m_infoShowArtist->isChecked();
        info[QStringLiteral("show_album")] = m_infoShowAlbum->isChecked();
        info[QStringLiteral("show_badge")] = m_infoShowBadge->isChecked();
        info[QStringLiteral("show_progress")] = m_infoShowProgress->isChecked();
        info[QStringLiteral("show_lyrics")] = m_infoShowLyrics->isChecked();
        info[QStringLiteral("karaoke_wipe")] = m_infoKaraoke->isChecked();
        info[QStringLiteral("show_translation")] = m_infoTranslation->isChecked();
        setObjFloat(info, QStringLiteral("lyric_offset_sec"), m_infoLyricOffset->value());
        info[QStringLiteral("title_override")] = m_infoTitleOverride->text();
        info[QStringLiteral("artist_override")] = m_infoArtistOverride->text();
        info[QStringLiteral("album_override")] = m_infoAlbumOverride->text();
        info[QStringLiteral("badge_override")] = m_infoBadgeOverride->text();
        info[QStringLiteral("accent_color")] = m_infoAccent->toRgbArray();
        info[QStringLiteral("text_color")] = m_infoText->toRgbArray();
        m_scene[QStringLiteral("info_panel")] = info;
    }

    // ---- spectrum ----
    {
        QJsonObject sp = m_scene.value(QStringLiteral("spectrum")).toObject();
        sp[QStringLiteral("enabled")] = m_specEnabled->isChecked();
        sp[QStringLiteral("layout")] = m_specLayout->currentData().toString();
        sp[QStringLiteral("style")] = m_specStyle->currentData().toString();
        setObjInt(sp, QStringLiteral("bar_count"), static_cast<int>(std::lround(m_specBarCount->value())));
        setObjFloat(sp, QStringLiteral("bar_width_ratio"), m_specBarWidth->value());
        setObjFloat(sp, QStringLiteral("height_scale"), m_specHeightScale->value());
        setObjFloat(sp, QStringLiteral("glow"), m_specGlow->value());
        setObjFloat(sp, QStringLiteral("opacity"), m_specOpacity->value());
        setObjInt(sp, QStringLiteral("polygon_sides"), static_cast<int>(std::lround(m_specPolySides->value())));
        setObjFloat(sp, QStringLiteral("rotation_speed"), m_specRotSpeed->value());
        sp[QStringLiteral("mini_waveform_under_cover")] = m_specMiniWave->isChecked();
        sp[QStringLiteral("color_from")] = m_specColorFrom->toRgbArray();
        sp[QStringLiteral("color_to")] = m_specColorTo->toRgbArray();
        m_scene[QStringLiteral("spectrum")] = sp;
    }

    // ---- dsp ----
    {
        QJsonObject dsp = m_scene.value(QStringLiteral("dsp")).toObject();
        setObjFloat(dsp, QStringLiteral("gain"), m_dspGain->value());
        setObjFloat(dsp, QStringLiteral("smooth"), m_dspSmooth->value());
        dsp[QStringLiteral("mirror")] = m_dspMirror->isChecked();
        dsp[QStringLiteral("beat_mode")] = m_dspBeatMode->currentData().toString();
        setObjFloat(dsp, QStringLiteral("kick_sensitivity"), m_dspKickSens->value());
        setObjFloat(dsp, QStringLiteral("auto_level"), m_dspAutoLevel->value());
        setObjFloat(dsp, QStringLiteral("transient_beat"), m_dspTransientBeat->value());
        setObjFloat(dsp, QStringLiteral("beat_smooth"), m_dspBeatSmooth->value());
        setObjFloat(dsp, QStringLiteral("eq_low"), m_dspEqLow->value());
        setObjFloat(dsp, QStringLiteral("eq_mid"), m_dspEqMid->value());
        setObjFloat(dsp, QStringLiteral("eq_high"), m_dspEqHigh->value());
        m_scene[QStringLiteral("dsp")] = dsp;
    }

    // ---- meters ----
    {
        QJsonObject m = m_scene.value(QStringLiteral("meters")).toObject();
        m[QStringLiteral("show_vu")] = m_metersVu->isChecked();
        m[QStringLiteral("show_lissajous")] = m_metersLissajous->isChecked();
        m_scene[QStringLiteral("meters")] = m;
    }

    // ---- particles ----
    {
        QJsonObject pt = m_scene.value(QStringLiteral("particles")).toObject();
        pt[QStringLiteral("enabled")] = m_partEnabled->isChecked();
        setObjInt(pt, QStringLiteral("count"), static_cast<int>(std::lround(m_partCount->value())));
        setObjFloat(pt, QStringLiteral("depth_3d"), m_partDepth3d->value());
        setObjFloat(pt, QStringLiteral("speed"), m_partSpeed->value());
        setObjFloat(pt, QStringLiteral("beat_boost"), m_partBeatBoost->value());
        setObjFloat(pt, QStringLiteral("vortex"), m_partVortex->value());
        setObjFloat(pt, QStringLiteral("size"), m_partSize->value());
        setObjFloat(pt, QStringLiteral("trail"), m_partTrail->value());
        setObjFloat(pt, QStringLiteral("opacity"), m_partOpacity->value());
        pt[QStringLiteral("color_from")] = m_partColorFrom->toRgbArray();
        pt[QStringLiteral("color_to")] = m_partColorTo->toRgbArray();
        m_scene[QStringLiteral("particles")] = pt;
    }

    // ---- postfx ----
    {
        QJsonObject fx = m_scene.value(QStringLiteral("postfx")).toObject();
        setObjFloat(fx, QStringLiteral("bloom_strength"), m_fxBloomStrength->value());
        setObjFloat(fx, QStringLiteral("bloom_threshold"), m_fxBloomThreshold->value());
        setObjFloat(fx, QStringLiteral("rgb_split_amount"), m_fxRgbSplit->value());
        setObjFloat(fx, QStringLiteral("rgb_split_beat_react"), m_fxRgbBeat->value());
        setObjFloat(fx, QStringLiteral("motion_blur_amount"), m_fxMotionBlur->value());
        fx[QStringLiteral("mirror_mode")] = m_fxMirrorMode->currentData().toString();
        setObjFloat(fx, QStringLiteral("vignette"), m_fxVignette->value());
        setObjFloat(fx, QStringLiteral("film_grain"), m_fxFilmGrain->value());
        setObjFloat(fx, QStringLiteral("exposure"), m_fxExposure->value());
        m_scene[QStringLiteral("postfx")] = fx;
    }

    emit sceneEdited(m_scene);
}

void InspectorPanel::loadScene(const QJsonObject& scene) {
    if (scene.isEmpty()) {
        return;
    }
    m_scene = scene;
    m_syncing = true;

    // stage3d
    {
        const QJsonObject s = scene.value(QStringLiteral("stage3d")).toObject();
        m_s3dEnabled->setChecked(s.value(QStringLiteral("enabled")).toBool(true));
        setComboByData(m_s3dStyle, s.value(QStringLiteral("style")).toString());
        const QJsonArray pos = s.value(QStringLiteral("position")).toArray();
        if (pos.size() >= 2) {
            m_s3dPosX->setValue(pos[0].toDouble(0.0));
            m_s3dPosY->setValue(pos[1].toDouble(0.0));
        }
        m_s3dScale->setValue(s.value(QStringLiteral("scale")).toDouble(1.0));
        m_s3dYaw->setValue(s.value(QStringLiteral("yaw_deg")).toDouble(24.0));
        m_s3dPitch->setValue(s.value(QStringLiteral("pitch_deg")).toDouble(0.0));
        m_s3dRoll->setValue(s.value(QStringLiteral("roll_deg")).toDouble(0.0));
        m_s3dThickness->setValue(s.value(QStringLiteral("slab_thickness")).toDouble(0.08));
        m_s3dCornerRadius->setValue(s.value(QStringLiteral("corner_radius")).toDouble(0.08));
        m_s3dIor->setValue(s.value(QStringLiteral("glass_ior")).toDouble(1.48));
        m_s3dFrosted->setValue(s.value(QStringLiteral("glass_frosted")).toDouble(0.35));
        m_s3dRimGlow->setValue(s.value(QStringLiteral("rim_glow")).toDouble(0.9));
        m_s3dSpecular->setValue(s.value(QStringLiteral("specular_sweep")).toDouble(0.7));
        m_s3dFloatAmp->setValue(s.value(QStringLiteral("float_amp")).toDouble(0.02));
        m_s3dFloatSway->setValue(s.value(QStringLiteral("float_sway_deg")).toDouble(2.5));
        m_s3dBeatBounce->setValue(s.value(QStringLiteral("beat_bounce")).toDouble(0.35));
        m_s3dFloorRefl->setValue(s.value(QStringLiteral("floor_reflection")).toDouble(0.38));
        m_s3dFloorOffset->setValue(s.value(QStringLiteral("floor_offset")).toDouble(0.68));
        m_s3dDiscExtrude->setValue(s.value(QStringLiteral("disc_extrude")).toDouble(0.55));
        m_s3dDiscRpm->setValue(s.value(QStringLiteral("disc_rpm")).toDouble(33.3));
        m_s3dTint->setRgbArray(s.value(QStringLiteral("glass_tint")).toArray());
    }

    // background
    {
        const QJsonObject bg = scene.value(QStringLiteral("background")).toObject();
        setComboByData(m_bgMode, bg.value(QStringLiteral("mode")).toString());
        setComboByData(m_bgFitMode, bg.value(QStringLiteral("fit_mode")).toString(QStringLiteral("FillCrop")));
        m_bgAmbientFeather->setValue(bg.value(QStringLiteral("ambient_feather")).toDouble(0.10));
        m_bgAmbientGlow->setValue(bg.value(QStringLiteral("ambient_glow")).toDouble(0.78));
        m_bgBlur->setValue(bg.value(QStringLiteral("blur")).toDouble(0.45));
        m_bgBrightness->setValue(bg.value(QStringLiteral("brightness")).toDouble(0.72));
        m_bgSaturation->setValue(bg.value(QStringLiteral("saturation")).toDouble(1.05));
        m_bgBeatZoom->setValue(bg.value(QStringLiteral("beat_zoom")).toDouble(0.04));
        m_bgDriftSpeed->setValue(bg.value(QStringLiteral("drift_speed")).toDouble(0.25));
    }

    // info_panel
    {
        const QJsonObject info = scene.value(QStringLiteral("info_panel")).toObject();
        m_infoEnabled->setChecked(info.value(QStringLiteral("enabled")).toBool(true));
        setComboByData(m_infoLayout, info.value(QStringLiteral("layout")).toString());
        m_infoGlassBg->setChecked(info.value(QStringLiteral("glass_card_bg")).toBool(true));
        m_infoGlassOpacity->setValue(info.value(QStringLiteral("glass_opacity")).toDouble(0.55));
        m_infoShowTitle->setChecked(info.value(QStringLiteral("show_title")).toBool(true));
        m_infoShowArtist->setChecked(info.value(QStringLiteral("show_artist")).toBool(true));
        m_infoShowAlbum->setChecked(info.value(QStringLiteral("show_album")).toBool(true));
        m_infoShowBadge->setChecked(info.value(QStringLiteral("show_badge")).toBool(true));
        m_infoShowProgress->setChecked(info.value(QStringLiteral("show_progress")).toBool(true));
        m_infoShowLyrics->setChecked(info.value(QStringLiteral("show_lyrics")).toBool(true));
        m_infoKaraoke->setChecked(info.value(QStringLiteral("karaoke_wipe")).toBool(true));
        m_infoTranslation->setChecked(info.value(QStringLiteral("show_translation")).toBool(true));
        m_infoLyricOffset->setValue(info.value(QStringLiteral("lyric_offset_sec")).toDouble(0.0));
        m_infoTitleOverride->setText(info.value(QStringLiteral("title_override")).toString());
        m_infoArtistOverride->setText(info.value(QStringLiteral("artist_override")).toString());
        m_infoAlbumOverride->setText(info.value(QStringLiteral("album_override")).toString());
        m_infoBadgeOverride->setText(info.value(QStringLiteral("badge_override")).toString());
        m_infoAccent->setRgbArray(info.value(QStringLiteral("accent_color")).toArray());
        m_infoText->setRgbArray(info.value(QStringLiteral("text_color")).toArray());
    }

    // spectrum
    {
        const QJsonObject sp = scene.value(QStringLiteral("spectrum")).toObject();
        m_specEnabled->setChecked(sp.value(QStringLiteral("enabled")).toBool(true));
        setComboByData(m_specLayout, sp.value(QStringLiteral("layout")).toString());
        setComboByData(m_specStyle, sp.value(QStringLiteral("style")).toString());
        m_specBarCount->setValue(sp.value(QStringLiteral("bar_count")).toDouble(64.0));
        m_specBarWidth->setValue(sp.value(QStringLiteral("bar_width_ratio")).toDouble(0.65));
        m_specHeightScale->setValue(sp.value(QStringLiteral("height_scale")).toDouble(1.0));
        m_specGlow->setValue(sp.value(QStringLiteral("glow")).toDouble(0.65));
        m_specOpacity->setValue(sp.value(QStringLiteral("opacity")).toDouble(0.9));
        m_specPolySides->setValue(sp.value(QStringLiteral("polygon_sides")).toDouble(6.0));
        m_specRotSpeed->setValue(sp.value(QStringLiteral("rotation_speed")).toDouble(0.0));
        m_specMiniWave->setChecked(sp.value(QStringLiteral("mini_waveform_under_cover")).toBool(false));
        m_specColorFrom->setRgbArray(sp.value(QStringLiteral("color_from")).toArray());
        m_specColorTo->setRgbArray(sp.value(QStringLiteral("color_to")).toArray());
    }

    // dsp
    {
        const QJsonObject dsp = scene.value(QStringLiteral("dsp")).toObject();
        m_dspGain->setValue(dsp.value(QStringLiteral("gain")).toDouble(1.45));
        m_dspSmooth->setValue(dsp.value(QStringLiteral("smooth")).toDouble(0.74));
        m_dspMirror->setChecked(dsp.value(QStringLiteral("mirror")).toBool(false));
        setComboByData(m_dspBeatMode, dsp.value(QStringLiteral("beat_mode")).toString(QStringLiteral("KickTransient")));
        m_dspKickSens->setValue(dsp.value(QStringLiteral("kick_sensitivity")).toDouble(1.15));
        m_dspAutoLevel->setValue(dsp.value(QStringLiteral("auto_level")).toDouble(0.75));
        m_dspTransientBeat->setValue(dsp.value(QStringLiteral("transient_beat")).toDouble(0.78));
        m_dspBeatSmooth->setValue(dsp.value(QStringLiteral("beat_smooth")).toDouble(0.78));
        m_dspEqLow->setValue(dsp.value(QStringLiteral("eq_low")).toDouble(1.0));
        m_dspEqMid->setValue(dsp.value(QStringLiteral("eq_mid")).toDouble(1.0));
        m_dspEqHigh->setValue(dsp.value(QStringLiteral("eq_high")).toDouble(1.0));
    }

    // meters
    {
        const QJsonObject m = scene.value(QStringLiteral("meters")).toObject();
        m_metersVu->setChecked(m.value(QStringLiteral("show_vu")).toBool(false));
        m_metersLissajous->setChecked(m.value(QStringLiteral("show_lissajous")).toBool(false));
    }

    // particles
    {
        const QJsonObject pt = scene.value(QStringLiteral("particles")).toObject();
        m_partEnabled->setChecked(pt.value(QStringLiteral("enabled")).toBool(true));
        m_partCount->setValue(pt.value(QStringLiteral("count")).toDouble(120.0));
        m_partDepth3d->setValue(pt.value(QStringLiteral("depth_3d")).toDouble(0.8));
        m_partSpeed->setValue(pt.value(QStringLiteral("speed")).toDouble(0.5));
        m_partBeatBoost->setValue(pt.value(QStringLiteral("beat_boost")).toDouble(0.7));
        m_partVortex->setValue(pt.value(QStringLiteral("vortex")).toDouble(0.15));
        m_partSize->setValue(pt.value(QStringLiteral("size")).toDouble(1.0));
        m_partTrail->setValue(pt.value(QStringLiteral("trail")).toDouble(0.3));
        m_partOpacity->setValue(pt.value(QStringLiteral("opacity")).toDouble(0.75));
        m_partColorFrom->setRgbArray(pt.value(QStringLiteral("color_from")).toArray());
        m_partColorTo->setRgbArray(pt.value(QStringLiteral("color_to")).toArray());
    }

    // postfx
    {
        const QJsonObject fx = scene.value(QStringLiteral("postfx")).toObject();
        m_fxBloomStrength->setValue(fx.value(QStringLiteral("bloom_strength")).toDouble(0.35));
        m_fxBloomThreshold->setValue(fx.value(QStringLiteral("bloom_threshold")).toDouble(0.72));
        m_fxRgbSplit->setValue(fx.value(QStringLiteral("rgb_split_amount")).toDouble(0.0));
        m_fxRgbBeat->setValue(fx.value(QStringLiteral("rgb_split_beat_react")).toDouble(0.25));
        m_fxMotionBlur->setValue(fx.value(QStringLiteral("motion_blur_amount")).toDouble(0.0));
        setComboByData(m_fxMirrorMode, fx.value(QStringLiteral("mirror_mode")).toString(QStringLiteral("None")));
        m_fxVignette->setValue(fx.value(QStringLiteral("vignette")).toDouble(0.28));
        m_fxFilmGrain->setValue(fx.value(QStringLiteral("film_grain")).toDouble(0.04));
        m_fxExposure->setValue(fx.value(QStringLiteral("exposure")).toDouble(1.0));
    }

    m_syncing = false;
}

// ============================================================================
// Tab Builders
// ============================================================================

QWidget* InspectorPanel::buildStage3DTab() {
    auto* page = new QWidget();
    auto* root = new QVBoxLayout(page);
    root->setContentsMargins(10, 10, 10, 12);
    root->setSpacing(9);

    auto wire = [this](ParamSlider* s) {
        connect(s, &ParamSlider::valueChanged, this, &InspectorPanel::commitEdit);
        return s;
    };

    // Card 1: Basic transform
    QVBoxLayout* b1 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("载体形态与空间姿态"), b1, page));
    m_s3dEnabled = new QCheckBox(QStringLiteral("启用 3D 专辑载体"), page);
    connect(m_s3dEnabled, &QCheckBox::toggled, this, &InspectorPanel::commitEdit);
    b1->addWidget(m_s3dEnabled);

    auto* styleForm = new QFormLayout();
    styleForm->setContentsMargins(0, 2, 0, 2);
    m_s3dStyle = new QComboBox(page);
    m_s3dStyle->addItem(QStringLiteral("悬浮玻璃板 (GlassSlab)"), QStringLiteral("GlassSlab"));
    m_s3dStyle->addItem(QStringLiteral("透明 CD 盒 (CdJewel)"), QStringLiteral("CdJewel"));
    m_s3dStyle->addItem(QStringLiteral("黑胶唱片封套 (VinylSleeve)"), QStringLiteral("VinylSleeve"));
    m_s3dStyle->addItem(QStringLiteral("复古透明磁带 (RetroCassette)"), QStringLiteral("RetroCassette"));
    connect(m_s3dStyle, &QComboBox::currentIndexChanged, this, &InspectorPanel::commitEdit);
    styleForm->addRow(QStringLiteral("样式"), m_s3dStyle);
    b1->addLayout(styleForm);

    b1->addWidget(wire(m_s3dPosX = new ParamSlider(QStringLiteral("水平位置 X"), -1.5, 1.5, 0.01, -0.35, 2, {}, page)));
    b1->addWidget(wire(m_s3dPosY = new ParamSlider(QStringLiteral("垂直位置 Y"), -1.0, 1.0, 0.01, 0.0, 2, {}, page)));
    b1->addWidget(wire(m_s3dScale = new ParamSlider(QStringLiteral("整体缩放"), 0.3, 2.0, 0.01, 1.0, 2, QStringLiteral("x"), page)));
    b1->addWidget(wire(m_s3dYaw = new ParamSlider(QStringLiteral("偏航角 Yaw（正值朝右）"), -55.0, 55.0, 0.5, 24.0, 1, QStringLiteral("°"), page)));
    b1->addWidget(wire(m_s3dPitch = new ParamSlider(QStringLiteral("俯仰角 Pitch"), -35.0, 35.0, 0.5, 0.0, 1, QStringLiteral("°"), page)));
    b1->addWidget(wire(m_s3dRoll = new ParamSlider(QStringLiteral("滚转角 Roll"), -35.0, 35.0, 0.5, 0.0, 1, QStringLiteral("°"), page)));

    // Card 2: Material & Glass Optics
    QVBoxLayout* b2 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("玻璃材质与光学折射"), b2, page));
    b2->addWidget(wire(m_s3dThickness = new ParamSlider(QStringLiteral("亚克力厚度"), 0.02, 0.35, 0.005, 0.08, 3, {}, page)));
    b2->addWidget(wire(m_s3dCornerRadius = new ParamSlider(QStringLiteral("圆角半径"), 0.0, 0.64, 0.005, 0.08, 3, {}, page)));
    b2->addWidget(wire(m_s3dIor = new ParamSlider(QStringLiteral("折射率 IOR"), 1.2, 2.0, 0.01, 1.48, 2, {}, page)));
    b2->addWidget(wire(m_s3dFrosted = new ParamSlider(QStringLiteral("磨砂透光度"), 0.0, 1.0, 0.01, 0.35, 2, {}, page)));
    b2->addWidget(wire(m_s3dRimGlow = new ParamSlider(QStringLiteral("边缘菲涅尔发光"), 0.0, 2.0, 0.01, 0.90, 2, {}, page)));
    b2->addWidget(wire(m_s3dSpecular = new ParamSlider(QStringLiteral("斜向高光扫掠"), 0.0, 2.0, 0.01, 0.70, 2, {}, page)));
    m_s3dTint = new ColorSwatchButton(QStringLiteral("玻璃染色"), page);
    connect(m_s3dTint, &ColorSwatchButton::colorChanged, this, &InspectorPanel::commitEdit);
    b2->addWidget(m_s3dTint);

    // Card 3: Motion, Reflection & Disc
    QVBoxLayout* b3 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("动态悬浮 · 倒影 · 碟片"), b3, page));
    b3->addWidget(wire(m_s3dFloatAmp = new ParamSlider(QStringLiteral("悬浮幅度"), 0.0, 0.12, 0.002, 0.02, 3, {}, page)));
    b3->addWidget(wire(m_s3dFloatSway = new ParamSlider(QStringLiteral("摆动角度"), 0.0, 12.0, 0.1, 2.5, 1, QStringLiteral("°"), page)));
    b3->addWidget(wire(m_s3dBeatBounce = new ParamSlider(QStringLiteral("鼓点回弹"), 0.0, 1.5, 0.01, 0.35, 2, {}, page)));
    b3->addWidget(wire(m_s3dFloorRefl = new ParamSlider(QStringLiteral("地面镜面倒影"), 0.0, 1.0, 0.01, 0.38, 2, {}, page)));
    b3->addWidget(wire(m_s3dFloorOffset = new ParamSlider(QStringLiteral("倒影地面距离"), 0.3, 1.6, 0.01, 0.68, 2, {}, page)));
    b3->addWidget(wire(m_s3dDiscExtrude = new ParamSlider(QStringLiteral("碟片抽出程度"), 0.0, 1.0, 0.01, 0.55, 2, {}, page)));
    b3->addWidget(wire(m_s3dDiscRpm = new ParamSlider(QStringLiteral("碟片 / 磁带转速"), 0.0, 120.0, 0.5, 33.3, 1, QStringLiteral(" RPM"), page)));

    root->addStretch();
    return page;
}

QWidget* InspectorPanel::buildBackgroundTab() {
    auto* page = new QWidget();
    auto* root = new QVBoxLayout(page);
    root->setContentsMargins(10, 10, 10, 12);
    root->setSpacing(9);

    auto wire = [this](ParamSlider* s) {
        connect(s, &ParamSlider::valueChanged, this, &InspectorPanel::commitEdit);
        return s;
    };

    QVBoxLayout* b1 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("背景渲染模式"), b1, page));
    auto* form = new QFormLayout();
    m_bgMode = new QComboBox(page);
    m_bgMode->addItem(QStringLiteral("自定义图片 (CustomImage)"), QStringLiteral("CustomImage"));
    m_bgMode->addItem(QStringLiteral("封面高斯模糊 (CoverBlur)"), QStringLiteral("CoverBlur"));
    m_bgMode->addItem(QStringLiteral("流体极光网格 (FluidMesh)"), QStringLiteral("FluidMesh"));
    connect(m_bgMode, &QComboBox::currentIndexChanged, this, &InspectorPanel::commitEdit);
    form->addRow(QStringLiteral("模式"), m_bgMode);

    m_bgFitMode = new QComboBox(page);
    m_bgFitMode->addItem(QStringLiteral("裁切铺满 (FillCrop)"), QStringLiteral("FillCrop"));
    m_bgFitMode->addItem(QStringLiteral("流光扩图 (AmbientGlow)"), QStringLiteral("AmbientGlow"));
    m_bgFitMode->addItem(QStringLiteral("柔焦扩图 (SoftMirror)"), QStringLiteral("SoftMirror"));
    connect(m_bgFitMode, &QComboBox::currentIndexChanged, this, &InspectorPanel::commitEdit);
    form->addRow(QStringLiteral("比例适配"), m_bgFitMode);
    b1->addLayout(form);

    b1->addWidget(wire(m_bgAmbientFeather = new ParamSlider(QStringLiteral("扩图羽化过渡"), 0.01, 0.35, 0.005, 0.10, 3, {}, page)));
    b1->addWidget(wire(m_bgAmbientGlow = new ParamSlider(QStringLiteral("流光流动强度"), 0.0, 1.5, 0.02, 0.78, 2, {}, page)));
    b1->addWidget(wire(m_bgBlur = new ParamSlider(QStringLiteral("模糊强度"), 0.0, 1.0, 0.01, 0.45, 2, {}, page)));
    b1->addWidget(wire(m_bgBrightness = new ParamSlider(QStringLiteral("亮度"), 0.05, 1.6, 0.01, 0.72, 2, {}, page)));
    b1->addWidget(wire(m_bgSaturation = new ParamSlider(QStringLiteral("饱和度"), 0.0, 2.0, 0.01, 1.05, 2, {}, page)));
    b1->addWidget(wire(m_bgBeatZoom = new ParamSlider(QStringLiteral("鼓点呼吸缩放"), 0.0, 0.25, 0.005, 0.04, 3, {}, page)));
    b1->addWidget(wire(m_bgDriftSpeed = new ParamSlider(QStringLiteral("流体漂移速度"), 0.0, 2.0, 0.01, 0.25, 2, {}, page)));

    QVBoxLayout* b2 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("背景素材与智能配色"), b2, page));
    auto* btnChoose = new QPushButton(QStringLiteral("选择背景图"), page);
    btnChoose->setObjectName(QStringLiteral("primaryBtn"));
    connect(btnChoose, &QPushButton::clicked, this, &InspectorPanel::chooseBackgroundRequested);
    b2->addWidget(btnChoose);

    auto* rowBtns = new QHBoxLayout();
    auto* btnClear = new QPushButton(QStringLiteral("清除背景图"), page);
    connect(btnClear, &QPushButton::clicked, this, &InspectorPanel::clearBackgroundRequested);
    auto* btnSync = new QPushButton(QStringLiteral("从封面同步配色"), page);
    connect(btnSync, &QPushButton::clicked, this, &InspectorPanel::syncPaletteRequested);
    rowBtns->addWidget(btnClear);
    rowBtns->addWidget(btnSync);
    b2->addLayout(rowBtns);

    root->addStretch();
    return page;
}

QWidget* InspectorPanel::buildInfoLyricsTab() {
    auto* page = new QWidget();
    auto* root = new QVBoxLayout(page);
    root->setContentsMargins(10, 10, 10, 12);
    root->setSpacing(9);

    auto wire = [this](ParamSlider* s) {
        connect(s, &ParamSlider::valueChanged, this, &InspectorPanel::commitEdit);
        return s;
    };
    auto wireCb = [this](QCheckBox* c) {
        connect(c, &QCheckBox::toggled, this, &InspectorPanel::commitEdit);
        return c;
    };

    QVBoxLayout* b1 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("排版与毛玻璃卡片"), b1, page));
    b1->addWidget(wireCb(m_infoEnabled = new QCheckBox(QStringLiteral("启用曲目信息与歌词图层"), page)));

    auto* form = new QFormLayout();
    m_infoLayout = new QComboBox(page);
    m_infoLayout->addItem(QStringLiteral("封面右侧 (RightOfCover)"), QStringLiteral("RightOfCover"));
    m_infoLayout->addItem(QStringLiteral("右侧毛玻璃卡片 (GlassCardRight)"), QStringLiteral("GlassCardRight"));
    m_infoLayout->addItem(QStringLiteral("居中叠加 (CenterOverlay)"), QStringLiteral("CenterOverlay"));
    m_infoLayout->addItem(QStringLiteral("底部信息栏 (BottomBar)"), QStringLiteral("BottomBar"));
    m_infoLayout->addItem(QStringLiteral("Minority 左下标签卡 (MinorityLowerThird)"), QStringLiteral("MinorityLowerThird"));
    m_infoLayout->addItem(QStringLiteral("8D 居中唱片进度 (CenterRingPlayer)"), QStringLiteral("CenterRingPlayer"));
    m_infoLayout->addItem(QStringLiteral("典雅衬线 OST 横幅 (EditorialHeader)"), QStringLiteral("EditorialHeader"));
    m_infoLayout->addItem(QStringLiteral("隐藏 (Hidden)"), QStringLiteral("Hidden"));
    connect(m_infoLayout, &QComboBox::currentIndexChanged, this, &InspectorPanel::commitEdit);
    form->addRow(QStringLiteral("布局"), m_infoLayout);
    b1->addLayout(form);

    b1->addWidget(wireCb(m_infoGlassBg = new QCheckBox(QStringLiteral("启用毛玻璃卡片背景"), page)));
    b1->addWidget(wire(m_infoGlassOpacity = new ParamSlider(QStringLiteral("卡片不透明度"), 0.0, 1.0, 0.01, 0.55, 2, {}, page)));

    QVBoxLayout* b2 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("显示要素与歌词同步"), b2, page));
    auto* grid = new QGridLayout();
    grid->setHorizontalSpacing(10);
    grid->setVerticalSpacing(5);
    grid->addWidget(wireCb(m_infoShowTitle = new QCheckBox(QStringLiteral("标题"), page)), 0, 0);
    grid->addWidget(wireCb(m_infoShowArtist = new QCheckBox(QStringLiteral("歌手"), page)), 0, 1);
    grid->addWidget(wireCb(m_infoShowAlbum = new QCheckBox(QStringLiteral("专辑"), page)), 1, 0);
    grid->addWidget(wireCb(m_infoShowBadge = new QCheckBox(QStringLiteral("格式徽标"), page)), 1, 1);
    grid->addWidget(wireCb(m_infoShowProgress = new QCheckBox(QStringLiteral("进度条"), page)), 2, 0);
    grid->addWidget(wireCb(m_infoShowLyrics = new QCheckBox(QStringLiteral("同步歌词"), page)), 2, 1);
    grid->addWidget(wireCb(m_infoKaraoke = new QCheckBox(QStringLiteral("逐字扫光"), page)), 3, 0);
    grid->addWidget(wireCb(m_infoTranslation = new QCheckBox(QStringLiteral("双语译文"), page)), 3, 1);
    b2->addLayout(grid);

    b2->addWidget(wire(m_infoLyricOffset = new ParamSlider(QStringLiteral("歌词时间偏移"), -5.0, 5.0, 0.05, 0.0, 2, QStringLiteral(" s"), page)));

    QVBoxLayout* b3 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("元数据覆盖与配色"), b3, page));
    auto* ovForm = new QFormLayout();
    ovForm->setVerticalSpacing(6);
    m_infoTitleOverride = new QLineEdit(page);
    m_infoTitleOverride->setPlaceholderText(QStringLiteral("留空则使用音频标签"));
    m_infoArtistOverride = new QLineEdit(page);
    m_infoArtistOverride->setPlaceholderText(QStringLiteral("留空则使用音频标签"));
    m_infoAlbumOverride = new QLineEdit(page);
    m_infoAlbumOverride->setPlaceholderText(QStringLiteral("留空则使用音频标签"));
    m_infoBadgeOverride = new QLineEdit(page);
    m_infoBadgeOverride->setPlaceholderText(QStringLiteral("如 Hi-Res / FLAC"));
    for (QLineEdit* le : {m_infoTitleOverride, m_infoArtistOverride, m_infoAlbumOverride, m_infoBadgeOverride}) {
        connect(le, &QLineEdit::textEdited, this, &InspectorPanel::commitEdit);
    }
    ovForm->addRow(QStringLiteral("标题覆盖"), m_infoTitleOverride);
    ovForm->addRow(QStringLiteral("歌手覆盖"), m_infoArtistOverride);
    ovForm->addRow(QStringLiteral("专辑覆盖"), m_infoAlbumOverride);
    ovForm->addRow(QStringLiteral("徽标覆盖"), m_infoBadgeOverride);
    b3->addLayout(ovForm);

    auto* swatchRow = new QHBoxLayout();
    m_infoAccent = new ColorSwatchButton(QStringLiteral("强调色"), page);
    m_infoText = new ColorSwatchButton(QStringLiteral("文字色"), page);
    connect(m_infoAccent, &ColorSwatchButton::colorChanged, this, &InspectorPanel::commitEdit);
    connect(m_infoText, &ColorSwatchButton::colorChanged, this, &InspectorPanel::commitEdit);
    swatchRow->addWidget(m_infoAccent);
    swatchRow->addWidget(m_infoText);
    b3->addLayout(swatchRow);

    root->addStretch();
    return page;
}

QWidget* InspectorPanel::buildSpectrumDspTab() {
    auto* page = new QWidget();
    auto* root = new QVBoxLayout(page);
    root->setContentsMargins(10, 10, 10, 12);
    root->setSpacing(9);

    auto wire = [this](ParamSlider* s) {
        connect(s, &ParamSlider::valueChanged, this, &InspectorPanel::commitEdit);
        return s;
    };

    QVBoxLayout* b1 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("频谱外观与布局"), b1, page));
    m_specEnabled = new QCheckBox(QStringLiteral("启用音频频谱"), page);
    connect(m_specEnabled, &QCheckBox::toggled, this, &InspectorPanel::commitEdit);
    b1->addWidget(m_specEnabled);

    m_specMiniWave = new QCheckBox(QStringLiteral("封面下方迷你波形 (OST 展台)"), page);
    connect(m_specMiniWave, &QCheckBox::toggled, this, &InspectorPanel::commitEdit);
    b1->addWidget(m_specMiniWave);

    auto* spForm = new QFormLayout();
    m_specLayout = new QComboBox(page);
    m_specLayout->addItem(QStringLiteral("右侧停靠 (RightDocked)"), QStringLiteral("RightDocked"));
    m_specLayout->addItem(QStringLiteral("底部通栏 (BottomFull)"), QStringLiteral("BottomFull"));
    m_specLayout->addItem(QStringLiteral("中心圆环 (CircleCenter)"), QStringLiteral("CircleCenter"));
    m_specLayout->addItem(QStringLiteral("8D 双环青蓝光环 (CircleHalo)"), QStringLiteral("CircleHalo"));
    m_specLayout->addItem(QStringLiteral("中心多边形 (PolygonCenter)"), QStringLiteral("PolygonCenter"));
    m_specLayout->addItem(QStringLiteral("示波折线 (WaveformLine)"), QStringLiteral("WaveformLine"));
    connect(m_specLayout, &QComboBox::currentIndexChanged, this, &InspectorPanel::commitEdit);
    spForm->addRow(QStringLiteral("布局"), m_specLayout);

    m_specStyle = new QComboBox(page);
    m_specStyle->addItem(QStringLiteral("圆角柱 (RoundBars)"), QStringLiteral("RoundBars"));
    m_specStyle->addItem(QStringLiteral("方柱 (Bars)"), QStringLiteral("Bars"));
    m_specStyle->addItem(QStringLiteral("锐利柱 (SharpBars)"), QStringLiteral("SharpBars"));
    m_specStyle->addItem(QStringLiteral("连续线条 (Line)"), QStringLiteral("Line"));
    m_specStyle->addItem(QStringLiteral("镜像对称柱 (MirrorBars)"), QStringLiteral("MirrorBars"));
    connect(m_specStyle, &QComboBox::currentIndexChanged, this, &InspectorPanel::commitEdit);
    spForm->addRow(QStringLiteral("柱形"), m_specStyle);
    b1->addLayout(spForm);

    b1->addWidget(wire(m_specBarCount = new ParamSlider(QStringLiteral("频谱柱数量"), 16, 160, 1, 64, 0, {}, page)));
    b1->addWidget(wire(m_specBarWidth = new ParamSlider(QStringLiteral("柱宽占比"), 0.15, 0.95, 0.01, 0.65, 2, {}, page)));
    b1->addWidget(wire(m_specHeightScale = new ParamSlider(QStringLiteral("高度倍率"), 0.2, 2.5, 0.02, 1.0, 2, QStringLiteral("x"), page)));
    b1->addWidget(wire(m_specGlow = new ParamSlider(QStringLiteral("辉光强度"), 0.0, 2.0, 0.02, 0.65, 2, {}, page)));
    b1->addWidget(wire(m_specOpacity = new ParamSlider(QStringLiteral("不透明度"), 0.05, 1.0, 0.01, 0.90, 2, {}, page)));
    b1->addWidget(wire(m_specPolySides = new ParamSlider(QStringLiteral("多边形边数"), 3, 12, 1, 6, 0, {}, page)));
    b1->addWidget(wire(m_specRotSpeed = new ParamSlider(QStringLiteral("旋转速度"), -2.0, 2.0, 0.02, 0.0, 2, {}, page)));

    auto* gradRow = new QHBoxLayout();
    m_specColorFrom = new ColorSwatchButton(QStringLiteral("起始色"), page);
    m_specColorTo = new ColorSwatchButton(QStringLiteral("结束色"), page);
    connect(m_specColorFrom, &ColorSwatchButton::colorChanged, this, &InspectorPanel::commitEdit);
    connect(m_specColorTo, &ColorSwatchButton::colorChanged, this, &InspectorPanel::commitEdit);
    gradRow->addWidget(m_specColorFrom);
    gradRow->addWidget(m_specColorTo);
    b1->addLayout(gradRow);

    QVBoxLayout* b2 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("DSP 节拍引擎与 AGC"), b2, page));
    b2->addWidget(wire(m_dspGain = new ParamSlider(QStringLiteral("输入增益 Gain"), 0.2, 4.0, 0.02, 1.45, 2, QStringLiteral("x"), page)));
    b2->addWidget(wire(m_dspSmooth = new ParamSlider(QStringLiteral("频谱平滑"), 0.1, 0.96, 0.01, 0.74, 2, {}, page)));
    m_dspMirror = new QCheckBox(QStringLiteral("左右对称镜像频谱"), page);
    connect(m_dspMirror, &QCheckBox::toggled, this, &InspectorPanel::commitEdit);
    b2->addWidget(m_dspMirror);

    auto* beatForm = new QFormLayout();
    m_dspBeatMode = new QComboBox(page);
    m_dspBeatMode->addItem(QStringLiteral("底鼓瞬态检测 (KickTransient)"), QStringLiteral("KickTransient"));
    m_dspBeatMode->addItem(QStringLiteral("低频包络 (LowFreqEnvelope)"), QStringLiteral("LowFreqEnvelope"));
    m_dspBeatMode->addItem(QStringLiteral("自定义频段 (SpectrumRange)"), QStringLiteral("SpectrumRange"));
    connect(m_dspBeatMode, &QComboBox::currentIndexChanged, this, &InspectorPanel::commitEdit);
    beatForm->addRow(QStringLiteral("触发模式"), m_dspBeatMode);
    b2->addLayout(beatForm);

    b2->addWidget(wire(m_dspKickSens = new ParamSlider(QStringLiteral("Kick 灵敏度"), 0.3, 2.5, 0.02, 1.15, 2, {}, page)));
    b2->addWidget(wire(m_dspAutoLevel = new ParamSlider(QStringLiteral("自动电平 AGC"), 0.0, 1.0, 0.01, 0.75, 2, {}, page)));
    b2->addWidget(wire(m_dspTransientBeat = new ParamSlider(QStringLiteral("瞬态冲击权重"), 0.0, 1.0, 0.01, 0.78, 2, {}, page)));
    b2->addWidget(wire(m_dspBeatSmooth = new ParamSlider(QStringLiteral("节拍衰减平滑"), 0.1, 0.96, 0.01, 0.78, 2, {}, page)));

    QVBoxLayout* b3 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("3 段视觉均衡器 (Visual EQ)"), b3, page));
    b3->addWidget(wire(m_dspEqLow = new ParamSlider(QStringLiteral("低频 Low"), 0.0, 2.5, 0.02, 1.0, 2, QStringLiteral("x"), page)));
    b3->addWidget(wire(m_dspEqMid = new ParamSlider(QStringLiteral("中频 Mid"), 0.0, 2.5, 0.02, 1.0, 2, QStringLiteral("x"), page)));
    b3->addWidget(wire(m_dspEqHigh = new ParamSlider(QStringLiteral("高频 High"), 0.0, 2.5, 0.02, 1.0, 2, QStringLiteral("x"), page)));

    QVBoxLayout* b4 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("复古模拟仪表"), b4, page));
    auto* mRow = new QHBoxLayout();
    m_metersVu = new QCheckBox(QStringLiteral("双针 VU 表"), page);
    m_metersLissajous = new QCheckBox(QStringLiteral("李萨如示波器"), page);
    connect(m_metersVu, &QCheckBox::toggled, this, &InspectorPanel::commitEdit);
    connect(m_metersLissajous, &QCheckBox::toggled, this, &InspectorPanel::commitEdit);
    mRow->addWidget(m_metersVu);
    mRow->addWidget(m_metersLissajous);
    b4->addLayout(mRow);

    root->addStretch();
    return page;
}

QWidget* InspectorPanel::buildParticlesFxTab() {
    auto* page = new QWidget();
    auto* root = new QVBoxLayout(page);
    root->setContentsMargins(10, 10, 10, 12);
    root->setSpacing(9);

    auto wire = [this](ParamSlider* s) {
        connect(s, &ParamSlider::valueChanged, this, &InspectorPanel::commitEdit);
        return s;
    };

    QVBoxLayout* b1 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("3D 粒子系统"), b1, page));
    m_partEnabled = new QCheckBox(QStringLiteral("启用粒子场"), page);
    connect(m_partEnabled, &QCheckBox::toggled, this, &InspectorPanel::commitEdit);
    b1->addWidget(m_partEnabled);

    b1->addWidget(wire(m_partCount = new ParamSlider(QStringLiteral("粒子数量"), 0, 500, 1, 120, 0, {}, page)));
    b1->addWidget(wire(m_partDepth3d = new ParamSlider(QStringLiteral("3D 纵深视差"), 0.0, 2.0, 0.02, 0.80, 2, {}, page)));
    b1->addWidget(wire(m_partSpeed = new ParamSlider(QStringLiteral("流动速度"), 0.0, 3.0, 0.02, 0.50, 2, {}, page)));
    b1->addWidget(wire(m_partBeatBoost = new ParamSlider(QStringLiteral("鼓点加速"), 0.0, 2.5, 0.02, 0.70, 2, {}, page)));
    b1->addWidget(wire(m_partVortex = new ParamSlider(QStringLiteral("旋涡强度"), -1.5, 1.5, 0.02, 0.15, 2, {}, page)));
    b1->addWidget(wire(m_partSize = new ParamSlider(QStringLiteral("粒子尺寸"), 0.2, 3.5, 0.02, 1.0, 2, {}, page)));
    b1->addWidget(wire(m_partTrail = new ParamSlider(QStringLiteral("拖尾长度"), 0.0, 1.0, 0.01, 0.30, 2, {}, page)));
    b1->addWidget(wire(m_partOpacity = new ParamSlider(QStringLiteral("不透明度"), 0.0, 1.0, 0.01, 0.75, 2, {}, page)));

    auto* pColorRow = new QHBoxLayout();
    m_partColorFrom = new ColorSwatchButton(QStringLiteral("粒子主色"), page);
    m_partColorTo = new ColorSwatchButton(QStringLiteral("粒子副色"), page);
    connect(m_partColorFrom, &ColorSwatchButton::colorChanged, this, &InspectorPanel::commitEdit);
    connect(m_partColorTo, &ColorSwatchButton::colorChanged, this, &InspectorPanel::commitEdit);
    pColorRow->addWidget(m_partColorFrom);
    pColorRow->addWidget(m_partColorTo);
    b1->addLayout(pColorRow);

    QVBoxLayout* b2 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("后期特效与电影质感 (PostFX)"), b2, page));
    b2->addWidget(wire(m_fxBloomStrength = new ParamSlider(QStringLiteral("泛光强度 Bloom"), 0.0, 1.8, 0.01, 0.35, 2, {}, page)));
    b2->addWidget(wire(m_fxBloomThreshold = new ParamSlider(QStringLiteral("泛光阈值"), 0.1, 1.2, 0.01, 0.72, 2, {}, page)));
    b2->addWidget(wire(m_fxRgbSplit = new ParamSlider(QStringLiteral("色差基础量 RGB Split"), 0.0, 1.0, 0.005, 0.0, 3, {}, page)));
    b2->addWidget(wire(m_fxRgbBeat = new ParamSlider(QStringLiteral("色差鼓点响应"), 0.0, 1.5, 0.01, 0.25, 2, {}, page)));
    b2->addWidget(wire(m_fxMotionBlur = new ParamSlider(QStringLiteral("动态模糊"), 0.0, 0.9, 0.01, 0.0, 2, {}, page)));

    auto* mirForm = new QFormLayout();
    m_fxMirrorMode = new QComboBox(page);
    m_fxMirrorMode->addItem(QStringLiteral("无镜像 (None)"), QStringLiteral("None"));
    m_fxMirrorMode->addItem(QStringLiteral("水平镜像 (Horizontal)"), QStringLiteral("Horizontal"));
    m_fxMirrorMode->addItem(QStringLiteral("垂直镜像 (Vertical)"), QStringLiteral("Vertical"));
    m_fxMirrorMode->addItem(QStringLiteral("四象限万花筒 (Quad)"), QStringLiteral("Quad"));
    connect(m_fxMirrorMode, &QComboBox::currentIndexChanged, this, &InspectorPanel::commitEdit);
    mirForm->addRow(QStringLiteral("画面镜像"), m_fxMirrorMode);
    b2->addLayout(mirForm);

    b2->addWidget(wire(m_fxVignette = new ParamSlider(QStringLiteral("暗角 Vignette"), 0.0, 1.0, 0.01, 0.28, 2, {}, page)));
    b2->addWidget(wire(m_fxFilmGrain = new ParamSlider(QStringLiteral("胶片颗粒"), 0.0, 0.35, 0.005, 0.04, 3, {}, page)));
    b2->addWidget(wire(m_fxExposure = new ParamSlider(QStringLiteral("画面曝光"), 0.4, 2.0, 0.01, 1.0, 2, QStringLiteral("x"), page)));

    root->addStretch();
    return page;
}

QWidget* InspectorPanel::buildExportTab() {
    auto* page = new QWidget();
    auto* root = new QVBoxLayout(page);
    root->setContentsMargins(10, 10, 10, 12);
    root->setSpacing(9);

    // Resolution & FPS
    QVBoxLayout* b1 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("分辨率与帧率"), b1, page));

    auto* chips = new QGridLayout();
    chips->setSpacing(5);
    auto addChip = [this, chips, page](const QString& text, int w, int h, int r, int c) {
        auto* btn = new QPushButton(text, page);
        btn->setObjectName(QStringLiteral("presetChip"));
        connect(btn, &QPushButton::clicked, this, [this, w, h]() {
            m_expWidth->setValue(w);
            m_expHeight->setValue(h);
        });
        chips->addWidget(btn, r, c);
    };
    addChip(QStringLiteral("1080p 16:9"), 1920, 1080, 0, 0);
    addChip(QStringLiteral("4K 16:9"),    3840, 2160, 0, 1);
    addChip(QStringLiteral("竖屏 9:16"),  1080, 1920, 1, 0);
    addChip(QStringLiteral("方形 1:1"),   1080, 1080, 1, 1);
    b1->addLayout(chips);

    auto* resRow = new QHBoxLayout();
    m_expWidth = new QSpinBox(page);
    m_expWidth->setRange(128, 7680);
    m_expWidth->setSingleStep(2);
    m_expWidth->setValue(1920);
    m_expWidth->setSuffix(QStringLiteral(" px"));
    m_expHeight = new QSpinBox(page);
    m_expHeight->setRange(128, 7680);
    m_expHeight->setSingleStep(2);
    m_expHeight->setValue(1080);
    m_expHeight->setSuffix(QStringLiteral(" px"));
    resRow->addWidget(new QLabel(QStringLiteral("宽"), page));
    resRow->addWidget(m_expWidth, 1);
    resRow->addWidget(new QLabel(QStringLiteral("× 高"), page));
    resRow->addWidget(m_expHeight, 1);
    b1->addLayout(resRow);

    auto* fpsForm = new QFormLayout();
    m_expFps = new QSpinBox(page);
    m_expFps->setRange(15, 120);
    m_expFps->setValue(60);
    m_expFps->setSuffix(QStringLiteral(" FPS"));
    fpsForm->addRow(QStringLiteral("导出帧率"), m_expFps);
    b1->addLayout(fpsForm);

    // Codec & Rate Control
    QVBoxLayout* b2 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("视频编码与码率控制"), b2, page));

    auto* encForm = new QFormLayout();
    encForm->setVerticalSpacing(7);

    m_expCodec = new QComboBox(page);
    m_expCodec->addItem(QStringLiteral("H.264 硬编 (NVIDIA NVENC)"), QStringLiteral("H264Nvenc"));
    m_expCodec->addItem(QStringLiteral("H.265 硬编 (NVIDIA NVENC)"), QStringLiteral("HevcNvenc"));
    m_expCodec->addItem(QStringLiteral("AV1 硬编 (NVIDIA NVENC)"), QStringLiteral("Av1Nvenc"));
    m_expCodec->addItem(QStringLiteral("AV1 软编 (SVT-AV1 · 推荐)"), QStringLiteral("LibSvtAv1"));
    m_expCodec->addItem(QStringLiteral("AV1 软编 (libaom-av1)"), QStringLiteral("LibAomAv1"));
    m_expCodec->addItem(QStringLiteral("H.264 软编 (libx264)"), QStringLiteral("LibX264"));
    m_expCodec->addItem(QStringLiteral("H.265 软编 (libx265)"), QStringLiteral("LibX265"));
    m_expCodec->addItem(QStringLiteral("ProRes 4444 (无损母版)"), QStringLiteral("ProRes4444"));
    connect(m_expCodec, &QComboBox::currentIndexChanged, this, [this]() {
        updateExportControlsState(true);
    });
    encForm->addRow(QStringLiteral("编码器"), m_expCodec);

    m_expRateControl = new QComboBox(page);
    m_expRateControl->addItem(QStringLiteral("恒定质量 (CQ / CRF)"), QStringLiteral("Quality"));
    m_expRateControl->addItem(QStringLiteral("目标码率 (Mbps)"), QStringLiteral("Bitrate"));
    connect(m_expRateControl, &QComboBox::currentIndexChanged, this, [this]() {
        updateExportControlsState(false);
    });
    encForm->addRow(QStringLiteral("控码模式"), m_expRateControl);

    m_expQualityLabel = new QLabel(QStringLiteral("CQ 质量"), page);
    m_expQuality = new QSpinBox(page);
    m_expQuality->setRange(1, 51);
    m_expQuality->setValue(19);
    m_expQuality->setToolTip(QStringLiteral("数值越小画质越高，文件越大"));
    encForm->addRow(m_expQualityLabel, m_expQuality);

    m_expBitrateLabel = new QLabel(QStringLiteral("目标码率"), page);
    m_expBitrate = new QSpinBox(page);
    m_expBitrate->setRange(1, 200);
    m_expBitrate->setValue(18);
    m_expBitrate->setSuffix(QStringLiteral(" Mbps"));
    encForm->addRow(m_expBitrateLabel, m_expBitrate);

    m_expAv1PresetLabel = new QLabel(QStringLiteral("AV1 速度预设"), page);
    m_expAv1Preset = new QSpinBox(page);
    m_expAv1Preset->setRange(0, 13);
    m_expAv1Preset->setValue(6);
    m_expAv1Preset->setToolTip(QStringLiteral("SVT-AV1: 0=最慢最佳 .. 13=最快；libaom: 0..8"));
    encForm->addRow(m_expAv1PresetLabel, m_expAv1Preset);

    m_expAudioMode = new QComboBox(page);
    m_expAudioMode->addItem(QStringLiteral("直接复制源音频流 (-c:a copy)"), QStringLiteral("StreamCopy"));
    m_expAudioMode->addItem(QStringLiteral("AAC 320kbps（最佳兼容）"), QStringLiteral("Aac320k"));
    m_expAudioMode->addItem(QStringLiteral("FLAC 无损重编码"), QStringLiteral("FlacLossless"));
    m_expAudioMode->addItem(QStringLiteral("Opus 256kbps"), QStringLiteral("Opus256k"));
    encForm->addRow(QStringLiteral("音频模式"), m_expAudioMode);

    b2->addLayout(encForm);

    // Range selection
    QVBoxLayout* b3 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("导出时间范围"), b3, page));
    m_expUseRange = new QCheckBox(QStringLiteral("仅导出时间轴选区 (In / Out)"), page);
    b3->addWidget(m_expUseRange);
    m_expRangeInfo = new QLabel(QStringLiteral("当前：整首曲目"), page);
    m_expRangeInfo->setObjectName(QStringLiteral("mutedLabel"));
    b3->addWidget(m_expRangeInfo);
    connect(m_expUseRange, &QCheckBox::toggled, this, [this]() {
        setExportRange(m_rangeInSec, m_rangeOutSec, m_rangeActive, m_totalDurationSec);
    });

    // Actions & Progress
    QVBoxLayout* b4 = nullptr;
    root->addWidget(makeSectionCard(QStringLiteral("执行导出"), b4, page));
    m_expStartBtn = new QPushButton(QStringLiteral("导出视频"), page);
    m_expStartBtn->setObjectName(QStringLiteral("exportBtn"));
    connect(m_expStartBtn, &QPushButton::clicked, this, &InspectorPanel::exportVideoRequested);
    b4->addWidget(m_expStartBtn);

    m_expCancelBtn = new QPushButton(QStringLiteral("强制终止导出"), page);
    m_expCancelBtn->setEnabled(false);
    m_expCancelBtn->setStyleSheet(QStringLiteral(
        "QPushButton { background-color: #991b1b; color: #ffffff; border: 1px solid #ef4444; border-radius: 6px; padding: 6px 10px; font-weight: 700; }"
        "QPushButton:hover { background-color: #b91c1c; }"
        "QPushButton:disabled { background-color: #242936; color: #64748b; border-color: #334155; }"
    ));
    connect(m_expCancelBtn, &QPushButton::clicked, this, &InspectorPanel::cancelExportRequested);
    b4->addWidget(m_expCancelBtn);

    auto* cancelHint = new QLabel(QStringLiteral("终止策略：MP4 自动删除未完成文件 · MKV 封装保留已导出片段"), page);
    cancelHint->setObjectName(QStringLiteral("mutedLabel"));
    cancelHint->setWordWrap(true);
    b4->addWidget(cancelHint);

    m_expSnapBtn = new QPushButton(QStringLiteral("保存 PNG 快照"), page);
    m_expSnapBtn->setObjectName(QStringLiteral("primaryBtn"));
    connect(m_expSnapBtn, &QPushButton::clicked, this, &InspectorPanel::saveSnapshotRequested);
    b4->addWidget(m_expSnapBtn);

    m_expProgress = new QProgressBar(page);
    m_expProgress->setRange(0, 100);
    m_expProgress->setValue(0);
    m_expProgress->setFormat(QStringLiteral("%p%"));
    b4->addWidget(m_expProgress);

    m_expStatus = new QLabel(QStringLiteral("就绪"), page);
    m_expStatus->setObjectName(QStringLiteral("mutedLabel"));
    m_expStatus->setWordWrap(true);
    b4->addWidget(m_expStatus);

    root->addStretch();
    return page;
}

void InspectorPanel::updateExportControlsState(bool resetDefaultQuality) {
    const QString codec = m_expCodec->currentData().toString();
    const bool isProRes = (codec == QLatin1String("ProRes4444"));
    const bool isNvenc = (codec == QLatin1String("H264Nvenc") || codec == QLatin1String("HevcNvenc") || codec == QLatin1String("Av1Nvenc"));
    const bool isAv1Soft = (codec == QLatin1String("LibSvtAv1") || codec == QLatin1String("LibAomAv1"));
    const bool isQualityMode = (m_expRateControl->currentData().toString() == QLatin1String("Quality"));

    m_expRateControl->setEnabled(!isProRes);

    const auto [qMin, qMax] = qualityRangeForCodec(codec);
    m_expQualityLabel->setText(isNvenc ? QStringLiteral("CQ 恒定质量") : QStringLiteral("CRF 恒定质量"));
    m_expQuality->setRange(qMin, qMax);
    if (resetDefaultQuality && !isProRes) {
        m_expQuality->setValue(defaultQualityForCodec(codec));
    }

    const bool showQ = !isProRes && isQualityMode;
    const bool showBr = !isProRes && !isQualityMode;
    m_expQualityLabel->setVisible(showQ);
    m_expQuality->setVisible(showQ);
    m_expBitrateLabel->setVisible(showBr);
    m_expBitrate->setVisible(showBr);

    if (codec == QLatin1String("LibAomAv1")) {
        m_expAv1Preset->setRange(0, 8);
        m_expAv1PresetLabel->setText(QStringLiteral("libaom cpu-used"));
    } else {
        m_expAv1Preset->setRange(0, 13);
        m_expAv1PresetLabel->setText(QStringLiteral("SVT-AV1 预设"));
    }
    m_expAv1PresetLabel->setVisible(isAv1Soft);
    m_expAv1Preset->setVisible(isAv1Soft);
}

void InspectorPanel::setExportRange(float inSec, float outSec, bool active, float totalDurationSec) {
    m_rangeInSec = inSec;
    m_rangeOutSec = outSec;
    m_rangeActive = active;
    m_totalDurationSec = totalDurationSec;

    if (m_expUseRange->isChecked() && m_rangeActive && m_rangeOutSec > m_rangeInSec + 0.19f) {
        m_expRangeInfo->setText(QStringLiteral("选区：%1 → %2（时长 %3 s）")
            .arg(WaveformTimeline::formatTime(m_rangeInSec))
            .arg(WaveformTimeline::formatTime(m_rangeOutSec))
            .arg(m_rangeOutSec - m_rangeInSec, 0, 'f', 1));
    } else if (m_rangeActive && m_rangeOutSec > m_rangeInSec + 0.19f) {
        m_expRangeInfo->setText(QStringLiteral("未勾选 · 可用选区 %1 → %2")
            .arg(WaveformTimeline::formatTime(m_rangeInSec))
            .arg(WaveformTimeline::formatTime(m_rangeOutSec)));
    } else {
        m_expRangeInfo->setText(QStringLiteral("当前：整首曲目（%1）")
            .arg(WaveformTimeline::formatTime(m_totalDurationSec)));
    }
}

void InspectorPanel::setExportProgress(bool running, uint32_t current, uint32_t total, const QString& statusText) {
    m_expStartBtn->setEnabled(!running);
    if (m_expCancelBtn) {
        m_expCancelBtn->setEnabled(running);
    }
    if (total > 0) {
        m_expProgress->setRange(0, static_cast<int>(total));
        m_expProgress->setValue(static_cast<int>(std::min(current, total)));
        m_expProgress->setFormat(QStringLiteral("%1 / %2 (%p%)").arg(current).arg(total));
    } else if (running) {
        m_expProgress->setRange(0, 0);
    } else {
        m_expProgress->setRange(0, 100);
    }
    if (!statusText.isEmpty()) {
        m_expStatus->setText(statusText);
    }
}

void InspectorPanel::focusExportTab() {
    m_tabs->setCurrentIndex(5);
}

QSize InspectorPanel::exportResolution() const {
    return QSize(m_expWidth->value(), m_expHeight->value());
}

QJsonObject InspectorPanel::buildExportSettings(const QString& outputPath) const {
    QJsonObject obj;
    obj[QStringLiteral("width")] = m_expWidth->value();
    obj[QStringLiteral("height")] = m_expHeight->value();
    obj[QStringLiteral("fps")] = m_expFps->value();
    obj[QStringLiteral("codec")] = m_expCodec->currentData().toString();
    obj[QStringLiteral("rate_control")] = m_expRateControl->currentData().toString();
    obj[QStringLiteral("quality")] = m_expQuality->value();
    obj[QStringLiteral("bitrate_mbps")] = m_expBitrate->value();
    obj[QStringLiteral("av1_speed_preset")] = m_expAv1Preset->value();
    obj[QStringLiteral("audio_mode")] = m_expAudioMode->currentData().toString();

    if (m_expUseRange->isChecked() && m_rangeActive && m_rangeOutSec > m_rangeInSec + 0.19f) {
        obj[QStringLiteral("start_sec")] = static_cast<double>(m_rangeInSec);
        obj[QStringLiteral("duration_sec")] = static_cast<double>(m_rangeOutSec - m_rangeInSec);
    } else {
        obj[QStringLiteral("start_sec")] = 0.0;
        obj[QStringLiteral("duration_sec")] = QJsonValue::Null;
    }
    obj[QStringLiteral("output_path")] = outputPath;
    return obj;
}
