#include "MainWindow.h"
#include "InspectorPanel.h"
#include "PresetLyricsPanel.h"
#include "PreviewWidget.h"
#include "WaveformTimeline.h"

#include <QAbstractSpinBox>
#include <QAction>
#include <QApplication>
#include <QButtonGroup>
#include <QDir>
#include <QFile>
#include <QFileDialog>
#include <QFileInfo>
#include <QFrame>
#include <QHBoxLayout>
#include <QJsonDocument>
#include <QLineEdit>
#include <QMessageBox>
#include <QShortcut>
#include <QSplitter>
#include <QStatusBar>
#include <QToolBar>
#include <QToolButton>
#include <QVBoxLayout>
#include <algorithm>
#include <cmath>

MainWindow::MainWindow(
    const QString& initialAudioPath,
    const QString& initialPresetSlug,
    QWidget* parent
)
    : QMainWindow(parent),
      m_bridge(1280, 720) {
    setWindowTitle(QStringLiteral("PrismViz Studio — 3D 音频可视化工作站"));
    resize(1520, 880);
    setMinimumSize(1180, 700);

    buildToolBar();
    buildCentralLayout();
    buildShortcuts();

    m_statusTrackPill = new QLabel(QStringLiteral("就绪"), this);
    m_statusTrackPill->setObjectName(QStringLiteral("statusPill"));
    m_statusExportPill = new QLabel(QStringLiteral("导出：空闲"), this);
    m_statusExportPill->setObjectName(QStringLiteral("statusPill"));
    statusBar()->addPermanentWidget(m_statusTrackPill);
    statusBar()->addPermanentWidget(m_statusExportPill);

    if (m_bridge.isValid()) {
        // Load requested audio or fall back to built-in demo track
        QJsonObject trackInfo;
        if (!initialAudioPath.isEmpty() && QFileInfo::exists(initialAudioPath)) {
            trackInfo = m_bridge.loadAudio(initialAudioPath);
            if (!trackInfo.isEmpty()) {
                m_currentAudioPath = initialAudioPath;
            } else {
                showBriefStatus(QStringLiteral("加载音频失败：%1，已回退至演示曲目").arg(m_bridge.takeLastError()), 6000);
                trackInfo = m_bridge.loadDemo();
            }
        } else {
            trackInfo = m_bridge.loadDemo();
        }
        updateTrackUi(trackInfo);

        // Apply requested preset or default scene
        if (!initialPresetSlug.isEmpty()) {
            const QJsonObject scene = m_bridge.applyPreset(initialPresetSlug);
            if (!scene.isEmpty()) {
                m_inspector->loadScene(scene);
                m_leftPanel->setActivePreset(initialPresetSlug);
            } else {
                m_inspector->loadScene(m_bridge.getSceneJson());
            }
        } else {
            m_inspector->loadScene(m_bridge.getSceneJson());
        }

        m_bridge.setVolume(0.85f);
        m_bridge.setPlaying(true);
        setPlayingUi(true);

        // Render preset thumbnails from active cover art
        refreshPresetThumbnails();
    } else {
        showBriefStatus(QStringLiteral("错误：无法初始化 PrismViz GPU 渲染上下文"), 10000);
    }

    m_frameClock.start();
    m_frameTimer = new QTimer(this);
    m_frameTimer->setTimerType(Qt::PreciseTimer);
    m_frameTimer->setInterval(16); // ~60 Hz
    connect(m_frameTimer, &QTimer::timeout, this, &MainWindow::onFrameTick);
    m_frameTimer->start();
}

void MainWindow::buildToolBar() {
    auto* tb = addToolBar(QStringLiteral("主工具栏"));
    tb->setObjectName(QStringLiteral("studioToolBar"));
    tb->setMovable(false);
    tb->setFloatable(false);

    auto* brand = new QLabel(QStringLiteral("◈ PrismViz"), tb);
    brand->setObjectName(QStringLiteral("brandBadge"));
    tb->addWidget(brand);
    tb->addSeparator();

    auto addBtn = [tb](const QString& text, const QString& tip, auto slot, QWidget* receiver, const char* objName = nullptr) {
        auto* act = new QAction(text, receiver);
        act->setToolTip(tip);
        QObject::connect(act, &QAction::triggered, receiver, slot);
        tb->addAction(act);
        if (objName) {
            if (auto* w = qobject_cast<QToolButton*>(tb->widgetForAction(act))) {
                w->setObjectName(QString::fromLatin1(objName));
            }
        }
        return act;
    };

    addBtn(QStringLiteral("打开音频"), QStringLiteral("加载音频文件 (Ctrl+O)"), &MainWindow::onOpenAudio, this);
    addBtn(QStringLiteral("背景图"),   QStringLiteral("选择自定义背景图片"), &MainWindow::onLoadBackground, this);
    addBtn(QStringLiteral("换封面"),   QStringLiteral("替换专辑封面并自动提取 4 色配色"), &MainWindow::onLoadCover, this);
    addBtn(QStringLiteral("加载歌词"), QStringLiteral("导入 LRC / TTML / QRC 歌词"), &MainWindow::onLoadLyrics, this);
    tb->addSeparator();
    addBtn(QStringLiteral("打开工程"), QStringLiteral("打开 .prism.json 工程文件"), &MainWindow::onOpenProject, this);
    addBtn(QStringLiteral("保存工程"), QStringLiteral("保存场景参数到 .prism.json (Ctrl+S)"), &MainWindow::onSaveProject, this);

    // Expanding spacer
    auto* spacer = new QWidget(tb);
    spacer->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Preferred);
    tb->addWidget(spacer);

    // Aspect ratio segmented switcher
    auto* aspectWrap = new QWidget(tb);
    auto* aspectLay = new QHBoxLayout(aspectWrap);
    aspectLay->setContentsMargins(0, 0, 6, 0);
    aspectLay->setSpacing(3);

    auto* aspectGroup = new QButtonGroup(this);
    aspectGroup->setExclusive(true);

    auto makeAspectBtn = [aspectWrap, aspectGroup, aspectLay](const QString& label, bool checked) {
        auto* b = new QPushButton(label, aspectWrap);
        b->setObjectName(QStringLiteral("segBtn"));
        b->setCheckable(true);
        b->setChecked(checked);
        b->setCursor(Qt::PointingHandCursor);
        aspectGroup->addButton(b);
        aspectLay->addWidget(b);
        return b;
    };

    m_aspect16x9Btn = makeAspectBtn(QStringLiteral("16:9"), true);
    m_aspect9x16Btn = makeAspectBtn(QStringLiteral("9:16"), false);
    m_aspect1x1Btn  = makeAspectBtn(QStringLiteral("1:1"),  false);

    connect(m_aspect16x9Btn, &QPushButton::clicked, this, [this]() { onSwitchAspect(1280, 720, QStringLiteral("16:9")); });
    connect(m_aspect9x16Btn, &QPushButton::clicked, this, [this]() { onSwitchAspect(540, 960, QStringLiteral("9:16")); });
    connect(m_aspect1x1Btn,  &QPushButton::clicked, this, [this]() { onSwitchAspect(720, 720, QStringLiteral("1:1")); });
    tb->addWidget(aspectWrap);

    tb->addSeparator();
    addBtn(QStringLiteral("截图 PNG"), QStringLiteral("保存当前帧高清 PNG 快照"), &MainWindow::onSaveSnapshot, this);
    addBtn(QStringLiteral("导出视频"), QStringLiteral("打开导出面板并开始离线视频渲染"), &MainWindow::onExportVideo, this, "exportToolbarBtn");
}

void MainWindow::buildCentralLayout() {
    auto* mainSplit = new QSplitter(Qt::Horizontal, this);
    mainSplit->setChildrenCollapsible(false);

    // Left: Preset Gallery + Interactive Lyrics
    m_leftPanel = new PresetLyricsPanel(mainSplit);
    connect(m_leftPanel, &PresetLyricsPanel::presetSelected, this, &MainWindow::onApplyPreset);
    connect(m_leftPanel, &PresetLyricsPanel::lyricSeekRequested, this, [this](float sec) {
        m_bridge.seek(sec);
        m_currentTimeSec = sec;
        m_timeline->setCurrentTime(sec);
        updateTimecode(sec, m_durationSec);
    });

    // Center: Preview Monitor + Waveform Timeline + Transport Bar
    auto* centerPanel = new QWidget(mainSplit);
    centerPanel->setObjectName(QStringLiteral("centerPanel"));
    auto* centerLay = new QVBoxLayout(centerPanel);
    centerLay->setContentsMargins(0, 0, 0, 0);
    centerLay->setSpacing(0);

    m_preview = new PreviewWidget(centerPanel);
    connect(m_preview, &PreviewWidget::clicked, this, [this]() {
        m_bridge.togglePlaying();
    });
    centerLay->addWidget(m_preview, 1);

    m_timeline = new WaveformTimeline(centerPanel);
    connect(m_timeline, &WaveformTimeline::seekRequested, this, [this](float sec) {
        m_bridge.seek(sec);
        m_currentTimeSec = sec;
        updateTimecode(sec, m_durationSec);
    });
    connect(m_timeline, &WaveformTimeline::rangeChanged, this, [this](float inSec, float outSec, bool active) {
        m_inspector->setExportRange(inSec, outSec, active, m_durationSec);
    });
    centerLay->addWidget(m_timeline);

    // Sleek transport bar below timeline
    auto* transport = new QFrame(centerPanel);
    transport->setObjectName(QStringLiteral("transportBar"));
    transport->setFixedHeight(48);
    auto* trLay = new QHBoxLayout(transport);
    trLay->setContentsMargins(12, 6, 12, 6);
    trLay->setSpacing(7);

    auto* backBtn = new QPushButton(QStringLiteral("-5s"), transport);
    backBtn->setObjectName(QStringLiteral("ghostBtn"));
    backBtn->setToolTip(QStringLiteral("快退 5 秒 (←)"));
    connect(backBtn, &QPushButton::clicked, this, [this]() {
        const float target = std::max(0.0f, m_currentTimeSec - 5.0f);
        m_bridge.seek(target);
        m_currentTimeSec = target;
        m_timeline->setCurrentTime(target);
    });
    trLay->addWidget(backBtn);

    m_playBtn = new QPushButton(QStringLiteral("▶"), transport);
    m_playBtn->setObjectName(QStringLiteral("playBtn"));
    m_playBtn->setToolTip(QStringLiteral("播放 / 暂停 (Space)"));
    m_playBtn->setCursor(Qt::PointingHandCursor);
    connect(m_playBtn, &QPushButton::clicked, this, [this]() {
        m_bridge.togglePlaying();
    });
    trLay->addWidget(m_playBtn);

    auto* fwdBtn = new QPushButton(QStringLiteral("+5s"), transport);
    fwdBtn->setObjectName(QStringLiteral("ghostBtn"));
    fwdBtn->setToolTip(QStringLiteral("快进 5 秒 (→)"));
    connect(fwdBtn, &QPushButton::clicked, this, [this]() {
        const float target = std::min(m_durationSec, m_currentTimeSec + 5.0f);
        m_bridge.seek(target);
        m_currentTimeSec = target;
        m_timeline->setCurrentTime(target);
    });
    trLay->addWidget(fwdBtn);

    m_timecodeLabel = new QLabel(QStringLiteral("00:00.0 / 00:00.0"), transport);
    m_timecodeLabel->setObjectName(QStringLiteral("timecodeLabel"));
    trLay->addWidget(m_timecodeLabel);

    trLay->addSpacing(8);

    auto* inBtn = new QPushButton(QStringLiteral("设起点 I"), transport);
    inBtn->setObjectName(QStringLiteral("ghostBtn"));
    inBtn->setToolTip(QStringLiteral("将当前播放位置设为导出起点 (I)"));
    connect(inBtn, &QPushButton::clicked, this, [this]() {
        m_timeline->setInPoint(m_currentTimeSec);
    });
    trLay->addWidget(inBtn);

    auto* outBtn = new QPushButton(QStringLiteral("设终点 O"), transport);
    outBtn->setObjectName(QStringLiteral("ghostBtn"));
    outBtn->setToolTip(QStringLiteral("将当前播放位置设为导出终点 (O)"));
    connect(outBtn, &QPushButton::clicked, this, [this]() {
        m_timeline->setOutPoint(m_currentTimeSec);
    });
    trLay->addWidget(outBtn);

    auto* clrBtn = new QPushButton(QStringLiteral("清选区"), transport);
    clrBtn->setObjectName(QStringLiteral("ghostBtn"));
    clrBtn->setToolTip(QStringLiteral("清除时间轴 In/Out 导出选区"));
    connect(clrBtn, &QPushButton::clicked, this, [this]() {
        m_timeline->clearRange();
    });
    trLay->addWidget(clrBtn);

    trLay->addStretch();

    auto* volIcon = new QLabel(QStringLiteral("音量"), transport);
    volIcon->setObjectName(QStringLiteral("mutedLabel"));
    trLay->addWidget(volIcon);

    m_volumeSlider = new QSlider(Qt::Horizontal, transport);
    m_volumeSlider->setRange(0, 100);
    m_volumeSlider->setValue(85);
    m_volumeSlider->setFixedWidth(96);
    connect(m_volumeSlider, &QSlider::valueChanged, this, [this](int val) {
        m_bridge.setVolume(static_cast<float>(val) / 100.0f);
        m_volumeLabel->setText(QStringLiteral("%1%").arg(val));
    });
    trLay->addWidget(m_volumeSlider);

    m_volumeLabel = new QLabel(QStringLiteral("85%"), transport);
    m_volumeLabel->setObjectName(QStringLiteral("mutedLabel"));
    m_volumeLabel->setFixedWidth(34);
    trLay->addWidget(m_volumeLabel);

    centerLay->addWidget(transport);

    // Right: 6-Tab Inspector Panel
    m_inspector = new InspectorPanel(mainSplit);
    connect(m_inspector, &InspectorPanel::sceneEdited, this, [this](const QJsonObject& scene) {
        if (!m_bridge.setSceneJson(scene)) {
            showBriefStatus(QStringLiteral("参数同步失败：%1").arg(m_bridge.takeLastError()), 4000);
        }
    });
    connect(m_inspector, &InspectorPanel::chooseBackgroundRequested, this, &MainWindow::onLoadBackground);
    connect(m_inspector, &InspectorPanel::clearBackgroundRequested, this, &MainWindow::onClearBackground);
    connect(m_inspector, &InspectorPanel::syncPaletteRequested, this, &MainWindow::onSyncPalette);
    connect(m_inspector, &InspectorPanel::exportVideoRequested, this, &MainWindow::onExportVideo);
    connect(m_inspector, &InspectorPanel::cancelExportRequested, this, &MainWindow::onCancelExport);
    connect(m_inspector, &InspectorPanel::saveSnapshotRequested, this, &MainWindow::onSaveSnapshot);

    mainSplit->addWidget(m_leftPanel);
    mainSplit->addWidget(centerPanel);
    mainSplit->addWidget(m_inspector);
    mainSplit->setStretchFactor(0, 0);
    mainSplit->setStretchFactor(1, 1);
    mainSplit->setStretchFactor(2, 0);
    mainSplit->setSizes({290, 880, 350});

    setCentralWidget(mainSplit);
}

void MainWindow::buildShortcuts() {
    auto addKey = [this](const QKeySequence& seq, auto fn) {
        auto* sc = new QShortcut(seq, this);
        sc->setContext(Qt::WindowShortcut);
        connect(sc, &QShortcut::activated, this, fn);
        return sc;
    };

    addKey(QKeySequence(Qt::Key_Space), [this]() {
        if (!isTextInputFocused()) {
            m_bridge.togglePlaying();
        }
    });
    addKey(QKeySequence(Qt::Key_Left), [this]() {
        if (!isTextInputFocused()) {
            const float target = std::max(0.0f, m_currentTimeSec - 5.0f);
            m_bridge.seek(target);
            m_currentTimeSec = target;
            m_timeline->setCurrentTime(target);
        }
    });
    addKey(QKeySequence(Qt::Key_Right), [this]() {
        if (!isTextInputFocused()) {
            const float target = std::min(m_durationSec, m_currentTimeSec + 5.0f);
            m_bridge.seek(target);
            m_currentTimeSec = target;
            m_timeline->setCurrentTime(target);
        }
    });
    addKey(QKeySequence(Qt::Key_I), [this]() {
        if (!isTextInputFocused()) {
            m_timeline->setInPoint(m_currentTimeSec);
            showBriefStatus(QStringLiteral("已设导出起点：%1").arg(WaveformTimeline::formatTime(m_currentTimeSec)), 2500);
        }
    });
    addKey(QKeySequence(Qt::Key_O), [this]() {
        if (!isTextInputFocused()) {
            m_timeline->setOutPoint(m_currentTimeSec);
            showBriefStatus(QStringLiteral("已设导出终点：%1").arg(WaveformTimeline::formatTime(m_currentTimeSec)), 2500);
        }
    });
    addKey(QKeySequence::Open, [this]() { onOpenAudio(); });
    addKey(QKeySequence::Save, [this]() { onSaveProject(); });
}

bool MainWindow::isTextInputFocused() const {
    QWidget* fw = QApplication::focusWidget();
    return qobject_cast<QLineEdit*>(fw) != nullptr || qobject_cast<QAbstractSpinBox*>(fw) != nullptr;
}

void MainWindow::showBriefStatus(const QString& msg, int timeoutMs) {
    statusBar()->showMessage(msg, timeoutMs);
}

void MainWindow::setPlayingUi(bool playing) {
    m_playBtn->setText(playing ? QStringLiteral("❚❚") : QStringLiteral("▶"));
}

void MainWindow::updateTimecode(float currentSec, float durationSec) {
    m_timecodeLabel->setText(QStringLiteral("%1 / %2")
        .arg(WaveformTimeline::formatTime(currentSec), WaveformTimeline::formatTime(durationSec)));
}

void MainWindow::updateTrackUi(const QJsonObject& trackInfo) {
    if (trackInfo.isEmpty()) {
        return;
    }
    m_durationSec = static_cast<float>(trackInfo.value(QStringLiteral("duration_sec")).toDouble(0.0));
    m_leftPanel->setTrackInfo(trackInfo);
    m_timeline->setDuration(m_durationSec);
    m_timeline->setLyricCues(m_leftPanel->lyricCueTimes());
    m_timeline->setPeaks(m_bridge.getWaveformPeaks(480));
    m_inspector->setExportRange(
        m_timeline->inPoint(),
        m_timeline->outPoint(),
        m_timeline->hasRange(),
        m_durationSec
    );
    updateTimecode(m_currentTimeSec, m_durationSec);

    const QString title = trackInfo.value(QStringLiteral("title")).toString(QStringLiteral("演示音轨"));
    const QString badge = trackInfo.value(QStringLiteral("format_badge")).toString();
    m_statusTrackPill->setText(badge.isEmpty() ? title : QStringLiteral("%1 · %2").arg(title, badge));
}

void MainWindow::refreshPresetThumbnails() {
    m_leftPanel->refreshThumbnails(m_bridge);
}

void MainWindow::renderSingleTick(float dtSec) {
    if (!m_bridge.isValid()) {
        return;
    }
    if (m_bridge.renderFrame(dtSec, m_frameScratch, m_lastTelemetry)) {
        const float instantFps = (dtSec > 0.001f) ? (1.0f / dtSec) : 60.0f;
        m_smoothedFps = m_smoothedFps * 0.88f + std::clamp(instantFps, 1.0f, 240.0f) * 0.12f;

        m_preview->setFrame(m_frameScratch, m_lastTelemetry, m_smoothedFps);
        m_currentTimeSec = m_lastTelemetry.time_sec;
        m_durationSec = std::max(m_durationSec, m_lastTelemetry.duration_sec);
        m_timeline->setDuration(m_durationSec);
        m_timeline->setCurrentTime(m_currentTimeSec);
        m_leftPanel->setActiveLyricIndex(m_lastTelemetry.active_lyric_idx);
        updateTimecode(m_currentTimeSec, m_durationSec);
        setPlayingUi(m_lastTelemetry.playing);
    }
}

void MainWindow::onFrameTick() {
    const qint64 nsec = m_frameClock.nsecsElapsed();
    m_frameClock.restart();
    const float dt = std::clamp(static_cast<float>(nsec) / 1.0e9f, 0.001f, 0.1f);
    renderSingleTick(dt);

    // Poll background video export progress
    const PrismExportProgress prog = m_bridge.pollExport();
    if (prog.running || m_wasExportRunning) {
        const QString msg = m_bridge.exportStatusMessage();
        m_inspector->setExportProgress(prog.running, prog.current_frame, prog.total_frames, msg);
        if (prog.running) {
            const int pct = (prog.total_frames > 0)
                ? static_cast<int>((static_cast<double>(prog.current_frame) / prog.total_frames) * 100.0)
                : 0;
            m_statusExportPill->setText(QStringLiteral("导出中 %1% (%2/%3)")
                .arg(pct)
                .arg(prog.current_frame)
                .arg(prog.total_frames));
        } else if (m_wasExportRunning) {
            if (prog.last_cancelled) {
                m_statusExportPill->setText(prog.last_ok ? QStringLiteral("导出：已中止（MKV 已保留）") : QStringLiteral("导出：已强制终止"));
            } else {
                m_statusExportPill->setText(prog.last_ok ? QStringLiteral("导出：已完成") : QStringLiteral("导出：失败"));
            }
            showBriefStatus(msg.isEmpty() ? (prog.last_ok ? QStringLiteral("视频导出完成！") : QStringLiteral("视频导出已终止或失败")) : msg, 7000);
        }
        m_wasExportRunning = prog.running;
    }
}

// ============================================================================
// Slots
// ============================================================================

void MainWindow::onOpenAudio() {
    const QString path = QFileDialog::getOpenFileName(
        this,
        QStringLiteral("打开音频文件"),
        QDir::homePath(),
        QStringLiteral("音频文件 (*.flac *.mp3 *.wav *.ogg *.m4a *.aac *.opus *.aiff);;所有文件 (*)")
    );
    if (path.isEmpty()) {
        return;
    }
    const QJsonObject info = m_bridge.loadAudio(path);
    if (info.isEmpty()) {
        QMessageBox::warning(this, QStringLiteral("加载音频失败"), m_bridge.takeLastError());
        return;
    }
    m_currentAudioPath = path;
    m_currentTimeSec = 0.0f;
    m_timeline->clearRange();
    updateTrackUi(info);
    m_inspector->loadScene(m_bridge.getSceneJson());
    refreshPresetThumbnails();
    showBriefStatus(QStringLiteral("已加载音频：%1").arg(QFileInfo(path).fileName()));
}

void MainWindow::onLoadBackground() {
    const QString path = QFileDialog::getOpenFileName(
        this,
        QStringLiteral("选择背景图片"),
        QDir::homePath(),
        QStringLiteral("图片文件 (*.png *.jpg *.jpeg *.webp *.bmp);;所有文件 (*)")
    );
    if (path.isEmpty()) {
        return;
    }
    if (!m_bridge.loadBackground(path)) {
        QMessageBox::warning(this, QStringLiteral("加载背景失败"), m_bridge.takeLastError());
        return;
    }
    m_inspector->loadScene(m_bridge.getSceneJson());
    showBriefStatus(QStringLiteral("已载入自定义背景：%1").arg(QFileInfo(path).fileName()));
}

void MainWindow::onClearBackground() {
    m_bridge.clearBackground();
    m_inspector->loadScene(m_bridge.getSceneJson());
    showBriefStatus(QStringLiteral("已清除自定义背景"));
}

void MainWindow::onLoadCover() {
    const QString path = QFileDialog::getOpenFileName(
        this,
        QStringLiteral("替换专辑封面"),
        QDir::homePath(),
        QStringLiteral("图片文件 (*.png *.jpg *.jpeg *.webp *.bmp);;所有文件 (*)")
    );
    if (path.isEmpty()) {
        return;
    }
    const QJsonObject scene = m_bridge.loadCover(path);
    if (scene.isEmpty()) {
        QMessageBox::warning(this, QStringLiteral("更换封面失败"), m_bridge.takeLastError());
        return;
    }
    m_inspector->loadScene(scene);
    refreshPresetThumbnails();
    showBriefStatus(QStringLiteral("已更新封面并自动同步配色：%1").arg(QFileInfo(path).fileName()));
}

void MainWindow::onLoadLyrics() {
    const QString path = QFileDialog::getOpenFileName(
        this,
        QStringLiteral("导入歌词文件"),
        QDir::homePath(),
        QStringLiteral("歌词文件 (*.lrc *.ttml *.qrc *.xml *.txt);;所有文件 (*)")
    );
    if (path.isEmpty()) {
        return;
    }
    const QJsonObject info = m_bridge.loadLyrics(path);
    if (info.isEmpty()) {
        QMessageBox::warning(this, QStringLiteral("导入歌词失败"), m_bridge.takeLastError());
        return;
    }
    updateTrackUi(info);
    showBriefStatus(QStringLiteral("已导入歌词：%1").arg(QFileInfo(path).fileName()));
}

void MainWindow::onOpenProject() {
    const QString path = QFileDialog::getOpenFileName(
        this,
        QStringLiteral("打开 PrismViz 工程"),
        QDir::homePath(),
        QStringLiteral("PrismViz 工程 (*.prism.json *.json);;所有文件 (*)")
    );
    if (path.isEmpty()) {
        return;
    }
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly)) {
        QMessageBox::warning(this, QStringLiteral("打开工程失败"), file.errorString());
        return;
    }
    const QJsonDocument doc = QJsonDocument::fromJson(file.readAll());
    if (!doc.isObject()) {
        QMessageBox::warning(this, QStringLiteral("工程格式无效"), QStringLiteral("所选文件不是有效的 JSON 场景对象。"));
        return;
    }
    const QJsonObject scene = doc.object();
    if (!m_bridge.setSceneJson(scene)) {
        QMessageBox::warning(this, QStringLiteral("应用工程失败"), m_bridge.takeLastError());
        return;
    }
    m_inspector->loadScene(m_bridge.getSceneJson());
    showBriefStatus(QStringLiteral("已打开工程：%1").arg(QFileInfo(path).fileName()));
}

void MainWindow::onSaveProject() {
    const QString path = QFileDialog::getSaveFileName(
        this,
        QStringLiteral("保存 PrismViz 工程"),
        QDir::home().filePath(QStringLiteral("scene.prism.json")),
        QStringLiteral("PrismViz 工程 (*.prism.json *.json)")
    );
    if (path.isEmpty()) {
        return;
    }
    QFile file(path);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        QMessageBox::warning(this, QStringLiteral("保存工程失败"), file.errorString());
        return;
    }
    const QJsonObject scene = m_bridge.getSceneJson();
    file.write(QJsonDocument(scene).toJson(QJsonDocument::Indented));
    showBriefStatus(QStringLiteral("工程已保存：%1").arg(QFileInfo(path).fileName()));
}

void MainWindow::onSyncPalette() {
    const QJsonObject scene = m_bridge.syncPalette();
    if (scene.isEmpty()) {
        showBriefStatus(QStringLiteral("配色同步失败：%1").arg(m_bridge.takeLastError()));
        return;
    }
    m_inspector->loadScene(scene);
    showBriefStatus(QStringLiteral("已从专辑封面同步 4 色主色调"));
}

void MainWindow::onApplyPreset(const QString& slug) {
    const QJsonObject scene = m_bridge.applyPreset(slug);
    if (scene.isEmpty()) {
        showBriefStatus(QStringLiteral("应用预设失败：%1").arg(m_bridge.takeLastError()));
        return;
    }
    m_inspector->loadScene(scene);
    showBriefStatus(QStringLiteral("已切换预设：%1").arg(slug));
}

void MainWindow::onSwitchAspect(int width, int height, const QString& label) {
    m_bridge.resizePreview(static_cast<uint32_t>(width), static_cast<uint32_t>(height));
    m_preview->setAspectHint(QSize(width, height), label);
    showBriefStatus(QStringLiteral("预览画幅已切换为 %1 (%2×%3)").arg(label).arg(width).arg(height), 3000);
}

void MainWindow::onSaveSnapshot() {
    const QSize res = m_inspector->exportResolution();
    const QString outPath = QFileDialog::getSaveFileName(
        this,
        QStringLiteral("保存高清 PNG 快照"),
        QDir::home().filePath(QStringLiteral("prismviz_snapshot.png")),
        QStringLiteral("PNG 图片 (*.png)")
    );
    if (outPath.isEmpty()) {
        return;
    }
    showBriefStatus(QStringLiteral("正在渲染 %1×%2 高清快照...").arg(res.width()).arg(res.height()), 5000);
    if (!m_bridge.saveSnapshot(outPath, static_cast<uint32_t>(res.width()), static_cast<uint32_t>(res.height()))) {
        QMessageBox::warning(this, QStringLiteral("保存快照失败"), m_bridge.takeLastError());
        return;
    }
    showBriefStatus(QStringLiteral("快照已保存：%1").arg(outPath), 6000);
}

void MainWindow::onExportVideo() {
    m_inspector->focusExportTab();
    if (m_bridge.pollExport().running) {
        showBriefStatus(QStringLiteral("已有导出任务正在运行中..."), 3000);
        return;
    }

    const QString defaultName = m_currentAudioPath.isEmpty()
        ? QStringLiteral("prismviz_output.mp4")
        : QStringLiteral("%1_prismviz.mp4").arg(QFileInfo(m_currentAudioPath).completeBaseName());

    const QString outPath = QFileDialog::getSaveFileName(
        this,
        QStringLiteral("导出视频文件"),
        QDir::home().filePath(defaultName),
        QStringLiteral("MP4 视频 (*.mp4);;MKV 视频 (*.mkv);;MOV 视频 (*.mov);;所有文件 (*)")
    );
    if (outPath.isEmpty()) {
        return;
    }

    const QJsonObject settings = m_inspector->buildExportSettings(outPath);
    if (!m_bridge.startExport(settings)) {
        QMessageBox::warning(this, QStringLiteral("启动导出失败"), m_bridge.takeLastError());
        return;
    }
    m_wasExportRunning = true;
    m_statusExportPill->setText(QStringLiteral("导出中 0%"));
    m_inspector->setExportProgress(true, 0, 0, QStringLiteral("正在初始化 GPU 渲染与 FFmpeg 管道..."));
    showBriefStatus(QStringLiteral("已启动后台视频导出：%1").arg(QFileInfo(outPath).fileName()), 5000);
}

void MainWindow::onCancelExport() {
    if (!m_bridge.pollExport().running) {
        return;
    }
    m_bridge.cancelExport();
    m_statusExportPill->setText(QStringLiteral("正在强制终止导出…"));
    showBriefStatus(QStringLiteral("已请求强制终止导出（MP4 将删除未完成文件，MKV 将保留已导出片段）"), 5000);
}
