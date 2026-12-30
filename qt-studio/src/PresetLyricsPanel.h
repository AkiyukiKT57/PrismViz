#pragma once

#include <QJsonArray>
#include <QJsonObject>
#include <QLabel>
#include <QListWidget>
#include <QPushButton>
#include <QVector>
#include <QWidget>

class PrismBridge;

class PresetCardButton : public QWidget {
    Q_OBJECT
public:
    PresetCardButton(const QString& slug, const QString& title, const QString& subtitle, QWidget* parent = nullptr);

    QString slug() const noexcept { return m_slug; }
    void setThumbnail(const QImage& image);
    void setActive(bool active);

signals:
    void clicked(const QString& slug);

protected:
    void mousePressEvent(QMouseEvent* event) override;
    void paintEvent(QPaintEvent* event) override;

private:
    QString m_slug;
    QString m_title;
    QString m_subtitle;
    QLabel* m_thumbLabel = nullptr;
    QLabel* m_titleLabel = nullptr;
    QLabel* m_subLabel = nullptr;
    bool m_active = false;
    bool m_hovered = false;

protected:
    void enterEvent(QEnterEvent* event) override;
    void leaveEvent(QEvent* event) override;
};

class PresetLyricsPanel : public QWidget {
    Q_OBJECT
public:
    explicit PresetLyricsPanel(QWidget* parent = nullptr);

    void refreshThumbnails(PrismBridge& bridge);
    void setActivePreset(const QString& slug);
    void setTrackInfo(const QJsonObject& trackInfo);
    void setActiveLyricIndex(int index);

    QVector<float> lyricCueTimes() const;

signals:
    void presetSelected(const QString& slug);
    void lyricSeekRequested(float timeSec);

private:
    struct LyricEntry {
        float startSec = 0.0f;
        float endSec = 0.0f;
        QString text;
        QString translation;
        bool hasWords = false;
    };

    QVector<PresetCardButton*> m_presetCards;
    QListWidget* m_lyricList = nullptr;
    QLabel* m_trackTitleLabel = nullptr;
    QLabel* m_trackMetaLabel = nullptr;
    QLabel* m_lyricCountBadge = nullptr;
    QVector<LyricEntry> m_lyrics;
    int m_activeLyricIdx = -1;
};
