#include "PrismController.h"

#include <KColorSchemeManager>
#include <KColorSchemeModel>

#include <QAbstractItemModel>
#include <QDir>
#include <QFile>
#include <QFileDialog>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QStandardPaths>
#include <algorithm>
#include <cmath>

namespace {

QColor rgbArrayToQColor(const QJsonArray& arr, const QColor& fallback) {
    if (arr.size() < 3) {
        return fallback;
    }
    const double r = std::clamp(arr[0].toDouble(fallback.redF()), 0.0, 1.0);
    const double g = std::clamp(arr[1].toDouble(fallback.greenF()), 0.0, 1.0);
    const double b = std::clamp(arr[2].toDouble(fallback.blueF()), 0.0, 1.0);
    return QColor::fromRgbF(static_cast<float>(r), static_cast<float>(g), static_cast<float>(b));
}

QJsonArray qColorToRgbArray(const QColor& c) {
    return QJsonArray{
        static_cast<double>(c.redF()),
        static_cast<double>(c.greenF()),
        static_cast<double>(c.blueF()),
    };
}

} // namespace

PrismController::PrismController(
    PresetThumbProvider* thumbProvider,
    const QString& initialAudioPath,
    const QString& initialPresetSlug,
    QObject* parent
)
    : QObject(parent),
      m_bridge(1280, 720),
      m_thumbProvider(thumbProvider) {
    buildPresetsCatalog();
    buildColorSchemesCatalog();

    m_bannerTimer.setSingleShot(true);
    connect(&m_bannerTimer, &QTimer::timeout, this, &PrismController::dismissBanner);

    if (m_bridge.isValid()) {
        QJsonObject trackInfo;
        if (!initialAudioPath.isEmpty() && QFileInfo::exists(initialAudioPath)) {
            trackInfo = m_bridge.loadAudio(initialAudioPath);
            if (!trackInfo.isEmpty()) {
                m_currentAudioPath = initialAudioPath;
            } else {
                showBanner(QStringLiteral("加载音频失败：%1，已回退至演示曲目").arg(m_bridge.takeLastError()), 2, 6000);
                trackInfo = m_bridge.loadDemo();
            }
        } else {
            trackInfo = m_bridge.loadDemo();
        }
        updateTrackState(trackInfo);

        if (!initialPresetSlug.isEmpty()) {
            const QJsonObject sc = m_bridge.applyPreset(initialPresetSlug);
            if (!sc.isEmpty()) {
                m_scene = sc;
                m_activePreset = initialPresetSlug;
            } else {
                m_scene = m_bridge.getSceneJson();
            }
        } else {
            m_scene = m_bridge.getSceneJson();
        }
        ++m_sceneRevision;

        m_bridge.setVolume(static_cast<float>(m_volume));
        m_bridge.setPlaying(true);
        m_playing = true;

        refreshPresetThumbnails();
        // Prime first frame immediately so startup never flashes blank
        renderImmediateFrame(0.016f);
    } else {
        showBanner(QStringLiteral("无法初始化 PrismViz Vulkan/GPU 渲染上下文"), 3, 0);
    }

    m_frameClock.start();
    m_frameTimer.setTimerType(Qt::PreciseTimer);
    m_frameTimer.setInterval(16);
    connect(&m_frameTimer, &QTimer::timeout, this, &PrismController::onFrameTick);
    m_frameTimer.start();
}

void PrismController::buildPresetsCatalog() {
    auto makePreset = [](const QString& slug, const QString& title, const QString& subtitle) {
        return QVariantMap{
            {QStringLiteral("slug"), slug},
            {QStringLiteral("title"), title},
            {QStringLiteral("subtitle"), subtitle},
        };
    };

    m_presetsModel = QVariantList{
        makePreset(QStringLiteral("glass"),     QStringLiteral("01 · 悬浮立体玻璃板"),  QStringLiteral("3D 亚克力折射 · 镜面地板倒影")),
        makePreset(QStringLiteral("cd"),        QStringLiteral("02 · CD / 黑胶抽出"),   QStringLiteral("透明盒半抽旋转碟片 · 彩虹反光")),
        makePreset(QStringLiteral("fluid"),     QStringLiteral("03 · 流体毛玻璃歌词"),  QStringLiteral("封面四色极光流场 · 磨砂歌词流")),
        makePreset(QStringLiteral("pulse"),     QStringLiteral("04 · 极光环形脉冲"),   QStringLiteral("中心环形频谱 · 3D 旋涡粒子爆发")),
        makePreset(QStringLiteral("retro"),     QStringLiteral("05 · 复古磁带示波器"),  QStringLiteral("双卷轴透明卡带 · VU 表与李萨如")),
        makePreset(QStringLiteral("minority"),  QStringLiteral("06 · 极简雪景底栏"),    QStringLiteral("全屏原图壁纸 · 锐利白条底栏卡")),
        makePreset(QStringLiteral("sky-halo"),  QStringLiteral("07 · 8D 全景青蓝光环"), QStringLiteral("双环发光频谱 · 进度滑行封面球")),
        makePreset(QStringLiteral("editorial"), QStringLiteral("08 · 典雅衬线 OST 展台"), QStringLiteral("磨砂顶栏 · 迷你波形与巨幅衬线")),
    };
}

void PrismController::buildColorSchemesCatalog() {
    m_colorSchemesModel.clear();
    auto* mgr = KColorSchemeManager::instance();
    if (!mgr || !mgr->model()) {
        return;
    }
    const QAbstractItemModel* model = mgr->model();
    const int rows = model->rowCount();
    for (int r = 0; r < rows; ++r) {
        const QModelIndex idx = model->index(r, 0);
        const QString name = idx.data(Qt::DisplayRole).toString();
        const QString id = idx.data(KColorSchemeModel::IdRole).toString();
        m_colorSchemesModel.append(QVariantMap{
            {QStringLiteral("id"), id},
            {QStringLiteral("name"), id.isEmpty() ? QStringLiteral("跟随 Plasma 系统默认") : name},
        });
    }
    m_activeColorSchemeId = mgr->activeSchemeId();
}

void PrismController::activateColorScheme(const QString& schemeId) {
    auto* mgr = KColorSchemeManager::instance();
    if (!mgr) {
        return;
    }
    if (schemeId.isEmpty()) {
        mgr->activateScheme(mgr->model()->index(0, 0));
    } else {
        mgr->activateSchemeId(schemeId);
    }
    m_activeColorSchemeId = mgr->activeSchemeId();
    emit colorSchemeChanged();
}

void PrismController::attachViewport(PrismViewportItem* viewport) {
    m_viewport = viewport;
    if (m_viewport && !m_frameBuffer.isNull()) {
        m_viewport->setFrame(m_frameBuffer);
    }
}

void PrismController::refreshPresetThumbnails() {
    if (!m_thumbProvider || !m_bridge.isValid()) {
        return;
    }
    for (const QVariant& item : m_presetsModel) {
        const QString slug = item.toMap().value(QStringLiteral("slug")).toString();
        const QImage thumb = m_bridge.renderPresetThumb(slug, 208, 117);
        if (!thumb.isNull()) {
            m_thumbProvider->setThumbnail(slug, thumb);
        }
    }
    ++m_thumbRevision;
    emit thumbRevisionChanged();
}

void PrismController::updateTrackState(const QJsonObject& trackInfo) {
    if (trackInfo.isEmpty()) {
        return;
    }
    m_trackTitle = trackInfo.value(QStringLiteral("title")).toString(QStringLiteral("未知曲目"));
    m_trackArtist = trackInfo.value(QStringLiteral("artist")).toString(QStringLiteral("未知歌手"));
    m_trackAlbum = trackInfo.value(QStringLiteral("album")).toString();
    m_formatBadge = trackInfo.value(QStringLiteral("format_badge")).toString(QStringLiteral("AUDIO"));
    m_durationSec = std::max(0.1, trackInfo.value(QStringLiteral("duration_sec")).toDouble(24.0));

    // Parse lyrics
    m_lyricsModel.clear();
    const QJsonArray arr = trackInfo.value(QStringLiteral("lyrics")).toArray();
    for (const QJsonValue& val : arr) {
        const QJsonObject obj = val.toObject();
        const double startSec = obj.value(QStringLiteral("start_sec")).toDouble();
        const double endSec = obj.value(QStringLiteral("end_sec")).toDouble();
        m_lyricsModel.append(QVariantMap{
            {QStringLiteral("startSec"), startSec},
            {QStringLiteral("endSec"), endSec},
            {QStringLiteral("timeStr"), formatTime(startSec)},
            {QStringLiteral("text"), obj.value(QStringLiteral("text")).toString()},
            {QStringLiteral("translation"), obj.value(QStringLiteral("translation")).toString()},
            {QStringLiteral("hasWords"), obj.value(QStringLiteral("has_words")).toBool(false)},
        });
    }

    // Fetch waveform peaks
    m_waveformPeaks.clear();
    const QVector<float> peaks = m_bridge.getWaveformPeaks(360);
    m_waveformPeaks.reserve(peaks.size());
    for (float p : peaks) {
        m_waveformPeaks.append(static_cast<double>(p));
    }

    // Reset range selection for new track
    m_rangeInSec = 0.0;
    m_rangeOutSec = m_durationSec;
    m_rangeActive = false;
    m_activeLyricIndex = -1;

    emit rangeChanged();
    emit activeLyricIndexChanged();
    emit trackChanged();
}

void PrismController::pushSceneToEngine() {
    if (m_bridge.isValid() && !m_scene.isEmpty()) {
        m_bridge.setSceneJson(m_scene);
    }
}

QVariant PrismController::getParam(const QString& section, const QString& key, const QVariant& fallback) const {
    const QJsonObject sec = m_scene.value(section).toObject();
    if (!sec.contains(key)) {
        return fallback;
    }
    return sec.value(key).toVariant();
}

double PrismController::getArrayParam(const QString& section, const QString& key, int index, double fallback) const {
    const QJsonArray arr = m_scene.value(section).toObject().value(key).toArray();
    if (index < 0 || index >= arr.size()) {
        return fallback;
    }
    return arr.at(index).toDouble(fallback);
}

QColor PrismController::getColorParam(const QString& section, const QString& key, const QColor& fallback) const {
    const QJsonArray arr = m_scene.value(section).toObject().value(key).toArray();
    return rgbArrayToQColor(arr, fallback);
}

void PrismController::setParam(const QString& section, const QString& key, const QVariant& value) {
    QJsonObject sec = m_scene.value(section).toObject();
    const QJsonValue newVal = QJsonValue::fromVariant(value);
    if (sec.value(key) == newVal) {
        return;
    }
    sec.insert(key, newVal);
    m_scene.insert(section, sec);
    pushSceneToEngine();
}

void PrismController::setArrayParam(const QString& section, const QString& key, int index, double value) {
    if (index < 0) {
        return;
    }
    QJsonObject sec = m_scene.value(section).toObject();
    QJsonArray arr = sec.value(key).toArray();
    while (arr.size() <= index) {
        arr.append(0.0);
    }
    if (std::abs(arr[index].toDouble() - value) < 1e-6) {
        return;
    }
    arr[index] = value;
    sec.insert(key, arr);
    m_scene.insert(section, sec);
    pushSceneToEngine();
}

void PrismController::setColorParam(const QString& section, const QString& key, const QColor& color) {
    if (!color.isValid()) {
        return;
    }
    const QColor prev = getColorParam(section, key, QColor());
    if (prev.isValid()
        && std::abs(prev.redF() - color.redF()) < 0.004f
        && std::abs(prev.greenF() - color.greenF()) < 0.004f
        && std::abs(prev.blueF() - color.blueF()) < 0.004f) {
        return;
    }
    QJsonObject sec = m_scene.value(section).toObject();
    sec.insert(key, qColorToRgbArray(color));
    m_scene.insert(section, sec);
    pushSceneToEngine();
}

void PrismController::applyPreset(const QString& slug) {
    if (!m_bridge.isValid()) {
        return;
    }
    const QJsonObject sc = m_bridge.applyPreset(slug);
    if (sc.isEmpty()) {
        showBanner(QStringLiteral("切换预设失败：%1").arg(m_bridge.takeLastError()), 3);
        return;
    }
    m_scene = sc;
    m_activePreset = slug;
    ++m_sceneRevision;
    emit activePresetChanged();
    emit sceneRevisionChanged();
}

void PrismController::syncPalette() {
    if (!m_bridge.isValid()) {
        return;
    }
    const QJsonObject sc = m_bridge.syncPalette();
    if (sc.isEmpty()) {
        return;
    }
    m_scene = sc;
    ++m_sceneRevision;
    emit sceneRevisionChanged();
    showBanner(QStringLiteral("已从专辑封面提取 4 主色并同步至当前场景"), 1, 3200);
}

void PrismController::switchAspect(int width, int height, const QString& label) {
    if (width <= 0 || height <= 0) {
        return;
    }
    m_bridge.resizePreview(static_cast<uint32_t>(width), static_cast<uint32_t>(height));
    m_aspectLabel = label;
    emit previewGeometryChanged();
}

void PrismController::togglePlaying() {
    m_bridge.togglePlaying();
}

void PrismController::setPlaying(bool play) {
    m_bridge.setPlaying(play);
}

void PrismController::seek(double timeSec) {
    const double clamped = std::clamp(timeSec, 0.0, m_durationSec);
    m_bridge.seek(static_cast<float>(clamped));
    m_currentTimeSec = clamped;
    emit telemetryChanged();
}

void PrismController::seekDelta(double deltaSec) {
    seek(m_currentTimeSec + deltaSec);
}

void PrismController::setVolume(double volume) {
    const double clamped = std::clamp(volume, 0.0, 1.0);
    if (std::abs(m_volume - clamped) < 1e-4) {
        return;
    }
    m_volume = clamped;
    m_bridge.setVolume(static_cast<float>(m_volume));
    emit volumeChanged();
}

void PrismController::setRangeInAtCurrent() {
    m_rangeActive = true;
    m_rangeInSec = std::clamp(m_currentTimeSec, 0.0, std::max(0.0, m_durationSec - 0.25));
    if (m_rangeOutSec <= m_rangeInSec + 0.2) {
        m_rangeOutSec = m_durationSec;
    }
    emit rangeChanged();
}

void PrismController::setRangeOutAtCurrent() {
    m_rangeActive = true;
    m_rangeOutSec = std::clamp(m_currentTimeSec, 0.25, m_durationSec);
    if (m_rangeInSec >= m_rangeOutSec - 0.2) {
        m_rangeInSec = 0.0;
    }
    emit rangeChanged();
}

void PrismController::clearRange() {
    m_rangeActive = false;
    m_rangeInSec = 0.0;
    m_rangeOutSec = m_durationSec;
    emit rangeChanged();
}

void PrismController::updateRange(double inSec, double outSec, bool active) {
    m_rangeInSec = std::clamp(inSec, 0.0, m_durationSec);
    m_rangeOutSec = std::clamp(outSec, 0.0, m_durationSec);
    m_rangeActive = active;
    emit rangeChanged();
}

QString PrismController::defaultBrowseDir() const {
    if (!m_currentAudioPath.isEmpty()) {
        return QFileInfo(m_currentAudioPath).absolutePath();
    }
    const QString music = QStandardPaths::writableLocation(QStandardPaths::MusicLocation);
    return music.isEmpty() ? QDir::homePath() : music;
}

void PrismController::openAudioDialog() {
    const QString path = QFileDialog::getOpenFileName(
        nullptr,
        QStringLiteral("打开音频文件"),
        defaultBrowseDir(),
        QStringLiteral("音频文件 (*.flac *.mp3 *.wav *.ogg *.opus *.m4a *.aac *.alac);;所有文件 (*)")
    );
    if (path.isEmpty()) {
        return;
    }
    const QJsonObject info = m_bridge.loadAudio(path);
    if (info.isEmpty()) {
        showBanner(QStringLiteral("打开音频失败：%1").arg(m_bridge.takeLastError()), 3, 6000);
        return;
    }
    m_currentAudioPath = path;
    updateTrackState(info);
    m_scene = m_bridge.getSceneJson();
    ++m_sceneRevision;
    emit sceneRevisionChanged();
    refreshPresetThumbnails();
    showBanner(QStringLiteral("已载入：%1 — %2").arg(m_trackTitle, m_trackArtist), 1, 3500);
}

void PrismController::loadBackgroundDialog() {
    const QString path = QFileDialog::getOpenFileName(
        nullptr,
        QStringLiteral("选择自定义背景图"),
        defaultBrowseDir(),
        QStringLiteral("图片文件 (*.png *.jpg *.jpeg *.webp *.bmp);;所有文件 (*)")
    );
    if (path.isEmpty()) {
        return;
    }
    if (!m_bridge.loadBackground(path)) {
        showBanner(QStringLiteral("加载背景图失败：%1").arg(m_bridge.takeLastError()), 3, 5000);
        return;
    }
    setParam(QStringLiteral("background"), QStringLiteral("mode"), QStringLiteral("CustomImage"));
    ++m_sceneRevision;
    emit sceneRevisionChanged();
    showBanner(QStringLiteral("已更换自定义背景图：%1").arg(QFileInfo(path).fileName()), 1, 3000);
}

void PrismController::clearBackground() {
    m_bridge.clearBackground();
    showBanner(QStringLiteral("已清除自定义背景图，恢复专辑封面背景"), 0, 2800);
}

void PrismController::loadCoverDialog() {
    const QString path = QFileDialog::getOpenFileName(
        nullptr,
        QStringLiteral("替换专辑封面"),
        defaultBrowseDir(),
        QStringLiteral("图片文件 (*.png *.jpg *.jpeg *.webp *.bmp);;所有文件 (*)")
    );
    if (path.isEmpty()) {
        return;
    }
    const QJsonObject sc = m_bridge.loadCover(path);
    if (sc.isEmpty()) {
        showBanner(QStringLiteral("加载封面失败：%1").arg(m_bridge.takeLastError()), 3, 5000);
        return;
    }
    m_scene = sc;
    ++m_sceneRevision;
    emit sceneRevisionChanged();
    refreshPresetThumbnails();
    showBanner(QStringLiteral("已替换专辑封面并同步提取配色"), 1, 3200);
}

void PrismController::loadLyricsDialog() {
    const QString path = QFileDialog::getOpenFileName(
        nullptr,
        QStringLiteral("加载外部同步歌词"),
        defaultBrowseDir(),
        QStringLiteral("歌词文件 (*.lrc *.elrc *.yrc *.qrc *.ttml *.xml *.srt *.vtt *.ass);;所有文件 (*)")
    );
    if (path.isEmpty()) {
        return;
    }
    const QJsonObject info = m_bridge.loadLyrics(path);
    if (info.isEmpty()) {
        showBanner(QStringLiteral("解析歌词失败：%1").arg(m_bridge.takeLastError()), 3, 5000);
        return;
    }
    updateTrackState(info);
    showBanner(QStringLiteral("已加载歌词：%1（共 %2 句）").arg(QFileInfo(path).fileName()).arg(m_lyricsModel.size()), 1, 3500);
}

void PrismController::openProjectDialog() {
    const QString path = QFileDialog::getOpenFileName(
        nullptr,
        QStringLiteral("打开 PrismViz 工程"),
        defaultBrowseDir(),
        QStringLiteral("PrismViz 工程 (*.prism.json *.json);;所有文件 (*)")
    );
    if (path.isEmpty()) {
        return;
    }
    QFile f(path);
    if (!f.open(QIODevice::ReadOnly)) {
        showBanner(QStringLiteral("无法读取工程文件：%1").arg(f.errorString()), 3, 5000);
        return;
    }
    const QJsonDocument doc = QJsonDocument::fromJson(f.readAll());
    if (!doc.isObject()) {
        showBanner(QStringLiteral("工程文件 JSON 格式无效"), 3, 5000);
        return;
    }
    QJsonObject obj = doc.object();
    const QJsonObject sceneObj = obj.contains(QStringLiteral("scene")) ? obj.value(QStringLiteral("scene")).toObject() : obj;
    if (!m_bridge.setSceneJson(sceneObj)) {
        showBanner(QStringLiteral("应用工程场景失败：%1").arg(m_bridge.takeLastError()), 3, 5000);
        return;
    }
    m_scene = sceneObj;
    ++m_sceneRevision;
    emit sceneRevisionChanged();
    showBanner(QStringLiteral("已打开工程：%1").arg(QFileInfo(path).fileName()), 1, 3500);
}

void PrismController::saveProjectDialog() {
    const QString suggested = QDir(defaultBrowseDir()).filePath(QStringLiteral("%1.prism.json").arg(m_trackTitle));
    const QString path = QFileDialog::getSaveFileName(
        nullptr,
        QStringLiteral("保存 PrismViz 工程"),
        suggested,
        QStringLiteral("PrismViz 工程 (*.prism.json);;JSON (*.json)")
    );
    if (path.isEmpty()) {
        return;
    }
    QFile f(path);
    if (!f.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        showBanner(QStringLiteral("保存工程失败：%1").arg(f.errorString()), 3, 5000);
        return;
    }
    QJsonObject root;
    root.insert(QStringLiteral("version"), 1);
    root.insert(QStringLiteral("preset"), m_activePreset);
    root.insert(QStringLiteral("audio_path"), m_currentAudioPath);
    root.insert(QStringLiteral("scene"), m_scene);
    f.write(QJsonDocument(root).toJson(QJsonDocument::Indented));
    showBanner(QStringLiteral("工程已保存至：%1").arg(QFileInfo(path).fileName()), 1, 3200);
}

void PrismController::saveSnapshotDialog(int width, int height) {
    const int w = std::max(128, width);
    const int h = std::max(128, height);
    const QString suggested = QDir(defaultBrowseDir()).filePath(QStringLiteral("%1_snapshot.png").arg(m_trackTitle));
    const QString path = QFileDialog::getSaveFileName(
        nullptr,
        QStringLiteral("保存高清 PNG 截图"),
        suggested,
        QStringLiteral("PNG 图像 (*.png)")
    );
    if (path.isEmpty()) {
        return;
    }
    if (!m_bridge.saveSnapshot(path, static_cast<uint32_t>(w), static_cast<uint32_t>(h))) {
        showBanner(QStringLiteral("截图失败：%1").arg(m_bridge.takeLastError()), 3, 5500);
        return;
    }
    showBanner(QStringLiteral("已保存 %1×%2 PNG 快照至 %3").arg(w).arg(h).arg(QFileInfo(path).fileName()), 1, 4000);
}

void PrismController::startExportDialog(const QVariantMap& settings) {
    if (m_exportRunning) {
        showBanner(QStringLiteral("已有后台导出任务正在进行中"), 2, 3500);
        return;
    }
    const QString codec = settings.value(QStringLiteral("codec"), QStringLiteral("H264Nvenc")).toString();
    QString ext = QStringLiteral("mp4");
    QString filter = QStringLiteral("MP4 视频 (*.mp4);;Matroska 视频 (*.mkv);;QuickTime MOV (*.mov)");
    if (codec == QLatin1String("ProRes4444")) {
        ext = QStringLiteral("mov");
        filter = QStringLiteral("QuickTime MOV (*.mov);;Matroska 视频 (*.mkv)");
    } else if (settings.value(QStringLiteral("audio_mode")).toString() == QLatin1String("FlacLossless")) {
        ext = QStringLiteral("mkv");
        filter = QStringLiteral("Matroska 视频 (*.mkv);;MP4 视频 (*.mp4)");
    }

    const QString suggested = QDir(defaultBrowseDir()).filePath(QStringLiteral("%1_prismviz.%2").arg(m_trackTitle, ext));
    const QString outputPath = QFileDialog::getSaveFileName(
        nullptr,
        QStringLiteral("选择视频导出路径"),
        suggested,
        filter
    );
    if (outputPath.isEmpty()) {
        return;
    }

    QJsonObject obj;
    obj.insert(QStringLiteral("width"), settings.value(QStringLiteral("width"), 1920).toInt());
    obj.insert(QStringLiteral("height"), settings.value(QStringLiteral("height"), 1080).toInt());
    obj.insert(QStringLiteral("fps"), settings.value(QStringLiteral("fps"), 60).toInt());
    obj.insert(QStringLiteral("codec"), codec);
    obj.insert(QStringLiteral("rate_control"), settings.value(QStringLiteral("rate_control"), QStringLiteral("Quality")).toString());
    obj.insert(QStringLiteral("quality"), settings.value(QStringLiteral("quality"), 19).toInt());
    obj.insert(QStringLiteral("bitrate_mbps"), settings.value(QStringLiteral("bitrate_mbps"), 18).toInt());
    obj.insert(QStringLiteral("av1_speed_preset"), settings.value(QStringLiteral("av1_speed_preset"), 6).toInt());
    obj.insert(QStringLiteral("audio_mode"), settings.value(QStringLiteral("audio_mode"), QStringLiteral("StreamCopy")).toString());

    const bool useRange = settings.value(QStringLiteral("use_range"), false).toBool();
    if (useRange && m_rangeActive && m_rangeOutSec > m_rangeInSec + 0.19) {
        obj.insert(QStringLiteral("start_sec"), m_rangeInSec);
        obj.insert(QStringLiteral("duration_sec"), m_rangeOutSec - m_rangeInSec);
    } else {
        obj.insert(QStringLiteral("start_sec"), 0.0);
        obj.insert(QStringLiteral("duration_sec"), QJsonValue::Null);
    }
    obj.insert(QStringLiteral("output_path"), outputPath);

    if (!m_bridge.startExport(obj)) {
        showBanner(QStringLiteral("启动导出失败：%1").arg(m_bridge.takeLastError()), 3, 6500);
        return;
    }
    m_exportRunning = true;
    m_exportCancelling = false;
    m_wasExportRunning = true;
    m_exportCurrentFrame = 0;
    m_exportTotalFrames = 0;
    m_exportStatusText = QStringLiteral("正在初始化导出管线…");
    emit exportChanged();
    showBanner(QStringLiteral("正在后台渲染导出：%1").arg(QFileInfo(outputPath).fileName()), 0, 0);
}

void PrismController::cancelExport() {
    if (!m_exportRunning || m_exportCancelling) {
        return;
    }
    m_exportCancelling = true;
    m_bridge.cancelExport();
    m_exportStatusText = m_bridge.exportStatusMessage();
    emit exportChanged();
}

double PrismController::exportProgressRatio() const {
    if (m_exportTotalFrames <= 0) {
        return 0.0;
    }
    return std::clamp(static_cast<double>(m_exportCurrentFrame) / static_cast<double>(m_exportTotalFrames), 0.0, 1.0);
}

QString PrismController::formatTime(double sec) const {
    const double s = std::max(0.0, sec);
    const int mins = static_cast<int>(s) / 60;
    const double rem = s - mins * 60.0;
    return QStringLiteral("%1:%2")
        .arg(mins, 2, 10, QLatin1Char('0'))
        .arg(rem, 4, 'f', 1, QLatin1Char('0'));
}

void PrismController::showBanner(const QString& text, int type, int autoHideMs) {
    m_bannerText = text;
    m_bannerType = type;
    m_bannerVisible = true;
    emit bannerChanged();

    m_bannerTimer.stop();
    if (autoHideMs > 0) {
        m_bannerTimer.start(autoHideMs);
    }
}

void PrismController::dismissBanner() {
    if (m_bannerVisible) {
        m_bannerVisible = false;
        emit bannerChanged();
    }
}

void PrismController::renderImmediateFrame(float dtSec) {
    if (!m_bridge.isValid()) {
        return;
    }
    PrismTelemetry tel{};
    if (m_bridge.renderFrame(dtSec, m_frameBuffer, tel)) {
        if (m_viewport) {
            m_viewport->setFrame(m_frameBuffer);
        }
        m_playing = tel.playing;
        m_currentTimeSec = static_cast<double>(tel.time_sec);
        m_beat = static_cast<double>(tel.beat);
        m_bass = static_cast<double>(tel.bass);
        m_mid = static_cast<double>(tel.mid);
        m_treble = static_cast<double>(tel.treble);
        m_agcGain = static_cast<double>(tel.agc_gain);
        m_vuLeft = static_cast<double>(tel.vu_left);
        m_vuRight = static_cast<double>(tel.vu_right);

        if (m_activeLyricIndex != tel.active_lyric_idx) {
            m_activeLyricIndex = tel.active_lyric_idx;
            emit activeLyricIndexChanged();
        }
        emit telemetryChanged();
    }
}

void PrismController::onFrameTick() {
    if (!m_bridge.isValid()) {
        return;
    }
    const qint64 nsec = m_frameClock.nsecsElapsed();
    m_frameClock.restart();
    const float dt = std::clamp(static_cast<float>(nsec) * 1e-9f, 0.001f, 0.1f);
    const double instFps = 1.0 / std::max(0.001, static_cast<double>(dt));
    m_fps = m_fps * 0.90 + instFps * 0.10;

    renderImmediateFrame(dt);

    // Poll background export task
    const PrismExportProgress ep = m_bridge.pollExport();
    if (ep.running || m_wasExportRunning) {
        m_exportRunning = ep.running;
        m_exportCurrentFrame = static_cast<int>(ep.current_frame);
        m_exportTotalFrames = static_cast<int>(ep.total_frames);
        const QString msg = m_bridge.exportStatusMessage();
        if (!msg.isEmpty()) {
            m_exportStatusText = msg;
        }
        emit exportChanged();

        if (!ep.running && m_wasExportRunning) {
            m_wasExportRunning = false;
            m_exportCancelling = false;
            emit exportChanged();
            if (ep.last_cancelled) {
                showBanner(
                    m_exportStatusText,
                    ep.last_ok ? 2 : 2,
                    7500
                );
            } else {
                showBanner(
                    ep.last_ok
                        ? QStringLiteral("视频导出完成：%1").arg(m_exportStatusText)
                        : QStringLiteral("视频导出失败：%1").arg(m_exportStatusText),
                    ep.last_ok ? 1 : 3,
                    ep.last_ok ? 7000 : 0
                );
            }
        }
    }
}
