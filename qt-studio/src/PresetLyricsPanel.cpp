#include "PresetLyricsPanel.h"
#include "PrismBridge.h"
#include "WaveformTimeline.h"

#include <QHBoxLayout>
#include <QMouseEvent>
#include <QPainter>
#include <QPainterPath>
#include <QPixmap>
#include <QScrollArea>
#include <QSplitter>
#include <QVBoxLayout>

PresetCardButton::PresetCardButton(const QString& slug, const QString& title, const QString& subtitle, QWidget* parent)
    : QWidget(parent), m_slug(slug), m_title(title), m_subtitle(subtitle) {
    setCursor(Qt::PointingHandCursor);
    setMinimumHeight(58);
    setMaximumHeight(64);
    setAttribute(Qt::WA_Hover, true);

    auto* layout = new QHBoxLayout(this);
    layout->setContentsMargins(7, 6, 9, 6);
    layout->setSpacing(9);

    m_thumbLabel = new QLabel(this);
    m_thumbLabel->setFixedSize(78, 44);
    m_thumbLabel->setAlignment(Qt::AlignCenter);
    m_thumbLabel->setStyleSheet(QStringLiteral(
        "background-color: #0e1118; border: 1px solid #2b3245; border-radius: 5px; color: #566075; font-size: 10px;"
    ));
    m_thumbLabel->setText(QStringLiteral("预览"));
    layout->addWidget(m_thumbLabel);

    auto* textCol = new QVBoxLayout();
    textCol->setSpacing(2);
    textCol->setContentsMargins(0, 0, 0, 0);

    m_titleLabel = new QLabel(title, this);
    m_titleLabel->setStyleSheet(QStringLiteral("font-size: 12px; font-weight: 700; color: #e5eaf5; background: transparent;"));
    m_subLabel = new QLabel(subtitle, this);
    m_subLabel->setStyleSheet(QStringLiteral("font-size: 10.8px; color: #7e8ca8; background: transparent;"));

    textCol->addStretch();
    textCol->addWidget(m_titleLabel);
    textCol->addWidget(m_subLabel);
    textCol->addStretch();
    layout->addLayout(textCol, 1);
}

void PresetCardButton::setThumbnail(const QImage& image) {
    if (image.isNull()) {
        return;
    }
    const QSize targetSz = m_thumbLabel->size() * m_thumbLabel->devicePixelRatioF();
    QPixmap scaled = QPixmap::fromImage(image).scaled(
        targetSz,
        Qt::KeepAspectRatioByExpanding,
        Qt::SmoothTransformation
    );
    // Center crop to exact 16:9 thumbnail box
    const int x = std::max(0, (scaled.width() - targetSz.width()) / 2);
    const int y = std::max(0, (scaled.height() - targetSz.height()) / 2);
    QPixmap cropped = scaled.copy(x, y, std::min(scaled.width(), targetSz.width()), std::min(scaled.height(), targetSz.height()));

    // Rounded corners mask
    QPixmap rounded(cropped.size());
    rounded.fill(Qt::transparent);
    QPainter p(&rounded);
    p.setRenderHint(QPainter::Antialiasing, true);
    QPainterPath path;
    path.addRoundedRect(rounded.rect(), 5.0 * devicePixelRatioF(), 5.0 * devicePixelRatioF());
    p.setClipPath(path);
    p.drawPixmap(0, 0, cropped);
    rounded.setDevicePixelRatio(m_thumbLabel->devicePixelRatioF());
    m_thumbLabel->setPixmap(rounded);
}

void PresetCardButton::setActive(bool active) {
    m_active = active;
    m_titleLabel->setStyleSheet(active
        ? QStringLiteral("font-size: 12px; font-weight: 700; color: #7dd3fc; background: transparent;")
        : QStringLiteral("font-size: 12px; font-weight: 700; color: #e5eaf5; background: transparent;"));
    m_thumbLabel->setStyleSheet(active
        ? QStringLiteral("background-color: #0e1118; border: 1px solid #38bdf8; border-radius: 5px;")
        : QStringLiteral("background-color: #0e1118; border: 1px solid #2b3245; border-radius: 5px;"));
    update();
}

void PresetCardButton::mousePressEvent(QMouseEvent* event) {
    if (event->button() == Qt::LeftButton) {
        emit clicked(m_slug);
    }
    QWidget::mousePressEvent(event);
}

void PresetCardButton::enterEvent(QEnterEvent*) {
    m_hovered = true;
    update();
}

void PresetCardButton::leaveEvent(QEvent*) {
    m_hovered = false;
    update();
}

void PresetCardButton::paintEvent(QPaintEvent*) {
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing, true);

    const QRectF r = QRectF(rect()).adjusted(0.75, 0.75, -0.75, -0.75);
    QColor bg("#1a1f2b");
    QColor border("#272d3d");
    qreal penW = 1.0;

    if (m_active) {
        bg = QColor("#16283a");
        border = QColor("#38bdf8");
        penW = 1.5;
    } else if (m_hovered) {
        bg = QColor("#212737");
        border = QColor("#41506e");
    }

    p.setBrush(bg);
    p.setPen(QPen(border, penW));
    p.drawRoundedRect(r, 8.0, 8.0);

    if (m_active) {
        // Left cyan indicator bar
        p.setPen(Qt::NoPen);
        p.setBrush(QColor("#38bdf8"));
        p.drawRoundedRect(QRectF(2.5, 11.0, 3.0, height() - 22.0), 1.5, 1.5);
    }
}

PresetLyricsPanel::PresetLyricsPanel(QWidget* parent)
    : QWidget(parent) {
    setObjectName(QStringLiteral("sidePanel"));
    setMinimumWidth(250);

    auto* root = new QVBoxLayout(this);
    root->setContentsMargins(0, 0, 0, 0);
    root->setSpacing(0);

    auto* splitter = new QSplitter(Qt::Vertical, this);
    splitter->setChildrenCollapsible(false);

    // ---- Top section: Style Preset Gallery ----
    auto* presetContainer = new QWidget(splitter);
    auto* presetLayout = new QVBoxLayout(presetContainer);
    presetLayout->setContentsMargins(10, 10, 10, 8);
    presetLayout->setSpacing(6);

    auto* presetHeader = new QHBoxLayout();
    auto* presetTitle = new QLabel(QStringLiteral("风格预设画廊"), presetContainer);
    presetTitle->setObjectName(QStringLiteral("panelHeader"));
    presetHeader->addWidget(presetTitle);
    presetHeader->addStretch();
    auto* presetHint = new QLabel(QStringLiteral("8 款实景渲染"), presetContainer);
    presetHint->setObjectName(QStringLiteral("mutedLabel"));
    presetHeader->addWidget(presetHint);
    presetLayout->addLayout(presetHeader);

    auto* presetScroll = new QScrollArea(presetContainer);
    presetScroll->setWidgetResizable(true);
    presetScroll->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    auto* cardsHost = new QWidget(presetScroll);
    auto* cardsLayout = new QVBoxLayout(cardsHost);
    cardsLayout->setContentsMargins(0, 0, 2, 0);
    cardsLayout->setSpacing(6);

    struct PresetDef {
        const char* slug;
        const char* title;
        const char* subtitle;
    };
    static constexpr PresetDef kPresets[] = {
        {"glass",     "01 · 悬浮立体玻璃板",  "3D 亚克力折射 · 地面倒影"},
        {"cd",        "02 · CD / 黑胶抽出",    "透明盒半抽碟片 · 彩虹反光"},
        {"fluid",     "03 · 流体毛玻璃歌词",  "极光流场 · 磨砂歌词卡片"},
        {"pulse",     "04 · 极光环形脉冲",    "环形光谱 · 节奏颗粒爆发"},
        {"retro",     "05 · 复古磁带示波器",  "双盘磁带 · VU 与李萨如图形"},
        {"minority",  "06 · Minority 极简底栏", "全幅高清壁纸 · 底部白柱标签卡"},
        {"sky-halo",  "07 · 8D 全景青蓝光环",  "双环径向光环 · 居中移动唱片球"},
        {"editorial", "08 · 典雅衬线 OST 展台", "顶部来源横幅 · 衬线大字 · 封面波形"},
    };

    for (const auto& def : kPresets) {
        auto* card = new PresetCardButton(
            QString::fromUtf8(def.slug),
            QString::fromUtf8(def.title),
            QString::fromUtf8(def.subtitle),
            cardsHost
        );
        connect(card, &PresetCardButton::clicked, this, [this](const QString& slug) {
            setActivePreset(slug);
            emit presetSelected(slug);
        });
        cardsLayout->addWidget(card);
        m_presetCards.push_back(card);
    }
    cardsLayout->addStretch();
    presetScroll->setWidget(cardsHost);
    presetLayout->addWidget(presetScroll, 1);

    // ---- Bottom section: Interactive Synced Lyrics ----
    auto* lyricsContainer = new QWidget(splitter);
    auto* lyricsLayout = new QVBoxLayout(lyricsContainer);
    lyricsLayout->setContentsMargins(10, 8, 10, 10);
    lyricsLayout->setSpacing(6);

    auto* lyricsHeader = new QHBoxLayout();
    auto* lyricsTitle = new QLabel(QStringLiteral("交互式同步歌词"), lyricsContainer);
    lyricsTitle->setObjectName(QStringLiteral("panelHeader"));
    lyricsHeader->addWidget(lyricsTitle);
    lyricsHeader->addStretch();
    m_lyricCountBadge = new QLabel(QStringLiteral("0 句"), lyricsContainer);
    m_lyricCountBadge->setObjectName(QStringLiteral("statusPill"));
    lyricsHeader->addWidget(m_lyricCountBadge);
    lyricsLayout->addLayout(lyricsHeader);

    // Compact track metadata card
    auto* trackCard = new QFrame(lyricsContainer);
    trackCard->setObjectName(QStringLiteral("sectionBox"));
    auto* trackCol = new QVBoxLayout(trackCard);
    trackCol->setContentsMargins(9, 7, 9, 7);
    trackCol->setSpacing(2);
    m_trackTitleLabel = new QLabel(QStringLiteral("未加载音频"), trackCard);
    m_trackTitleLabel->setStyleSheet(QStringLiteral("font-weight: 700; font-size: 12px; color: #eef2ff;"));
    m_trackTitleLabel->setWordWrap(false);
    m_trackMetaLabel = new QLabel(QStringLiteral("点击顶部「打开音频」开始创作"), trackCard);
    m_trackMetaLabel->setStyleSheet(QStringLiteral("font-size: 11px; color: #8c98b0;"));
    trackCol->addWidget(m_trackTitleLabel);
    trackCol->addWidget(m_trackMetaLabel);
    lyricsLayout->addWidget(trackCard);

    m_lyricList = new QListWidget(lyricsContainer);
    m_lyricList->setVerticalScrollMode(QAbstractItemView::ScrollPerPixel);
    m_lyricList->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    m_lyricList->setSelectionMode(QAbstractItemView::NoSelection);
    connect(m_lyricList, &QListWidget::itemClicked, this, [this](QListWidgetItem* item) {
        if (!item) {
            return;
        }
        const int row = m_lyricList->row(item);
        if (row >= 0 && row < m_lyrics.size()) {
            emit lyricSeekRequested(m_lyrics[row].startSec);
        }
    });
    lyricsLayout->addWidget(m_lyricList, 1);

    splitter->addWidget(presetContainer);
    splitter->addWidget(lyricsContainer);
    splitter->setStretchFactor(0, 5);
    splitter->setStretchFactor(1, 6);
    splitter->setSizes({350, 390});

    root->addWidget(splitter);
    setActivePreset(QStringLiteral("glass"));
}

void PresetLyricsPanel::refreshThumbnails(PrismBridge& bridge) {
    if (!bridge.isValid()) {
        return;
    }
    for (PresetCardButton* card : m_presetCards) {
        const QImage thumb = bridge.renderPresetThumb(card->slug(), 160, 90);
        if (!thumb.isNull()) {
            card->setThumbnail(thumb);
        }
    }
}

void PresetLyricsPanel::setActivePreset(const QString& slug) {
    for (PresetCardButton* card : m_presetCards) {
        card->setActive(card->slug() == slug);
    }
}

void PresetLyricsPanel::setTrackInfo(const QJsonObject& trackInfo) {
    const QString title = trackInfo.value(QStringLiteral("title")).toString(QStringLiteral("未命名曲目"));
    const QString artist = trackInfo.value(QStringLiteral("artist")).toString();
    const QString badge = trackInfo.value(QStringLiteral("format_badge")).toString();
    const float dur = static_cast<float>(trackInfo.value(QStringLiteral("duration_sec")).toDouble(0.0));

    m_trackTitleLabel->setText(title);
    QStringList metaParts;
    if (!artist.isEmpty()) {
        metaParts << artist;
    }
    if (!badge.isEmpty()) {
        metaParts << badge;
    }
    if (dur > 0.0f) {
        metaParts << WaveformTimeline::formatTime(dur);
    }
    m_trackMetaLabel->setText(metaParts.isEmpty() ? QStringLiteral("已就绪") : metaParts.join(QStringLiteral(" · ")));

    m_lyrics.clear();
    m_lyricList->clear();
    m_activeLyricIdx = -1;

    const QJsonArray arr = trackInfo.value(QStringLiteral("lyrics")).toArray();
    m_lyrics.reserve(arr.size());
    for (const QJsonValue& val : arr) {
        const QJsonObject obj = val.toObject();
        LyricEntry e;
        e.startSec = static_cast<float>(obj.value(QStringLiteral("start_sec")).toDouble(0.0));
        e.endSec = static_cast<float>(obj.value(QStringLiteral("end_sec")).toDouble(0.0));
        e.text = obj.value(QStringLiteral("text")).toString();
        e.translation = obj.value(QStringLiteral("translation")).toString();
        e.hasWords = obj.value(QStringLiteral("has_words")).toBool(false);
        m_lyrics.push_back(e);

        auto* item = new QListWidgetItem();
        auto* rowWidget = new QWidget(m_lyricList);
        rowWidget->setObjectName(QStringLiteral("lyricRow"));
        rowWidget->setCursor(Qt::PointingHandCursor);
        auto* rowLayout = new QVBoxLayout(rowWidget);
        rowLayout->setContentsMargins(8, 5, 8, 5);
        rowLayout->setSpacing(2);

        auto* topRow = new QHBoxLayout();
        topRow->setSpacing(5);
        auto* timeLabel = new QLabel(WaveformTimeline::formatTime(e.startSec), rowWidget);
        timeLabel->setObjectName(QStringLiteral("lyricTime"));
        timeLabel->setStyleSheet(QStringLiteral(
            "font-family: 'JetBrains Mono', 'Noto Sans Mono'; font-size: 10px; color: #67728a; background: transparent;"
        ));
        topRow->addWidget(timeLabel);

        if (e.hasWords) {
            auto* wordBadge = new QLabel(QStringLiteral("逐字"), rowWidget);
            wordBadge->setStyleSheet(QStringLiteral(
                "font-size: 9.5px; color: #38bdf8; background-color: rgba(56,189,248,0.14); "
                "border: 1px solid rgba(56,189,248,0.4); border-radius: 4px; padding: 0px 4px;"
            ));
            topRow->addWidget(wordBadge);
        }
        topRow->addStretch();
        rowLayout->addLayout(topRow);

        auto* mainLabel = new QLabel(e.text, rowWidget);
        mainLabel->setObjectName(QStringLiteral("lyricMain"));
        mainLabel->setWordWrap(true);
        mainLabel->setStyleSheet(QStringLiteral("font-size: 12px; color: #dbe4f7; background: transparent;"));
        rowLayout->addWidget(mainLabel);

        if (!e.translation.isEmpty()) {
            auto* trLabel = new QLabel(e.translation, rowWidget);
            trLabel->setObjectName(QStringLiteral("lyricTr"));
            trLabel->setWordWrap(true);
            trLabel->setStyleSheet(QStringLiteral("font-size: 10.8px; color: #7e8ca8; background: transparent;"));
            rowLayout->addWidget(trLabel);
        }

        item->setSizeHint(rowWidget->sizeHint());
        m_lyricList->addItem(item);
        m_lyricList->setItemWidget(item, rowWidget);
    }

    m_lyricCountBadge->setText(QStringLiteral("%1 句").arg(m_lyrics.size()));
    if (m_lyrics.isEmpty()) {
        auto* emptyItem = new QListWidgetItem(QStringLiteral("暂无歌词 · 点击顶部「加载歌词」导入 LRC/TTML/QRC"));
        emptyItem->setFlags(Qt::NoItemFlags);
        emptyItem->setForeground(QColor("#67728a"));
        m_lyricList->addItem(emptyItem);
    }
}

void PresetLyricsPanel::setActiveLyricIndex(int index) {
    if (index == m_activeLyricIdx) {
        return;
    }

    auto applyRowStyle = [this](int row, bool active) {
        if (row < 0 || row >= m_lyrics.size() || row >= m_lyricList->count()) {
            return;
        }
        QWidget* w = m_lyricList->itemWidget(m_lyricList->item(row));
        if (!w) {
            return;
        }
        w->setStyleSheet(active
            ? QStringLiteral("QWidget#lyricRow { background-color: rgba(56, 189, 248, 0.16); border: 1px solid rgba(56, 189, 248, 0.45); border-radius: 6px; }")
            : QStringLiteral("QWidget#lyricRow { background-color: transparent; border: 1px solid transparent; border-radius: 6px; }"));
        if (auto* mainLabel = w->findChild<QLabel*>(QStringLiteral("lyricMain"))) {
            mainLabel->setStyleSheet(active
                ? QStringLiteral("font-size: 12.2px; font-weight: 700; color: #7dd3fc; background: transparent;")
                : QStringLiteral("font-size: 12px; font-weight: 400; color: #dbe4f7; background: transparent;"));
        }
        if (auto* timeLabel = w->findChild<QLabel*>(QStringLiteral("lyricTime"))) {
            timeLabel->setStyleSheet(active
                ? QStringLiteral("font-family: 'JetBrains Mono', 'Noto Sans Mono'; font-size: 10px; color: #38bdf8; background: transparent;")
                : QStringLiteral("font-family: 'JetBrains Mono', 'Noto Sans Mono'; font-size: 10px; color: #67728a; background: transparent;"));
        }
    };

    applyRowStyle(m_activeLyricIdx, false);
    m_activeLyricIdx = index;
    applyRowStyle(m_activeLyricIdx, true);

    if (m_activeLyricIdx >= 0 && m_activeLyricIdx < m_lyricList->count()) {
        m_lyricList->scrollToItem(m_lyricList->item(m_activeLyricIdx), QAbstractItemView::PositionAtCenter);
    }
}

QVector<float> PresetLyricsPanel::lyricCueTimes() const {
    QVector<float> out;
    out.reserve(m_lyrics.size());
    for (const auto& e : m_lyrics) {
        out.push_back(e.startSec);
    }
    return out;
}
