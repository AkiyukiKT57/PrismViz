import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.prismviz.kde 1.0

Rectangle {
    id: root

    Kirigami.Theme.colorSet: Kirigami.Theme.Header
    Kirigami.Theme.inherit: false
    color: Kirigami.Theme.backgroundColor
    implicitHeight: mainCol.implicitHeight

    ColumnLayout {
        id: mainCol
        anchors.fill: parent
        spacing: 0

        Kirigami.Separator { Layout.fillWidth: true }

        // Mirrored Waveform Timeline with In/Out Export Handles
        WaveformTimeline {
            id: waveform
            Layout.fillWidth: true
            Layout.preferredHeight: 62
            Layout.topMargin: 4
            Layout.leftMargin: Kirigami.Units.smallSpacing
            Layout.rightMargin: Kirigami.Units.smallSpacing

            peaks: prism.waveformPeaks
            durationSec: prism.durationSec
            currentTimeSec: prism.currentTimeSec
            rangeInSec: prism.rangeInSec
            rangeOutSec: prism.rangeOutSec
            rangeActive: prism.rangeActive

            backgroundColor: Kirigami.Theme.alternateBackgroundColor
            borderColor: Qt.alpha(Kirigami.Theme.textColor, 0.16)
            accentColor: Kirigami.Theme.highlightColor
            unplayedColor: Qt.alpha(Kirigami.Theme.textColor, 0.28)
            textColor: Kirigami.Theme.textColor
            handleColor: Kirigami.Theme.neutralTextColor

            onSeekRequested: function(sec) {
                prism.seek(sec)
            }
            onUserRangeUpdated: function(inSec, outSec, active) {
                prism.updateRange(inSec, outSec, active)
            }
        }

        // Elisa-inspired Native KDE Media Transport Bar
        RowLayout {
            Layout.fillWidth: true
            Layout.leftMargin: Kirigami.Units.largeSpacing
            Layout.rightMargin: Kirigami.Units.largeSpacing
            Layout.topMargin: 2
            Layout.bottomMargin: Kirigami.Units.smallSpacing * 2
            spacing: Kirigami.Units.smallSpacing

            // Mini Now-Playing Identity Badge (Elisa style)
            RowLayout {
                Layout.preferredWidth: 192
                Layout.minimumWidth: 120
                Layout.maximumWidth: 230
                spacing: Kirigami.Units.smallSpacing + 2

                Rectangle {
                    Layout.preferredWidth: 36
                    Layout.preferredHeight: 36
                    radius: Kirigami.Units.cornerRadius
                    color: Kirigami.Theme.alternateBackgroundColor
                    border.width: 1
                    border.color: Qt.alpha(Kirigami.Theme.textColor, 0.14)
                    clip: true

                    Image {
                        anchors.fill: parent
                        fillMode: Image.PreserveAspectCrop
                        cache: false
                        source: "image://prismthumbs/" + prism.activePreset + "?v=" + prism.thumbRevision
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1

                    QQC2.Label {
                        Layout.fillWidth: true
                        text: prism.trackTitle
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                    }

                    QQC2.Label {
                        Layout.fillWidth: true
                        text: prism.trackArtist
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                        color: Kirigami.Theme.disabledTextColor
                        elide: Text.ElideRight
                    }
                }
            }

            Item { Layout.fillWidth: true }

            // Core Transport Buttons
            QQC2.ToolButton {
                icon.name: "media-seek-backward"
                text: "-5s"
                display: QQC2.AbstractButton.IconOnly
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "快退 5 秒 (←)"
                onClicked: prism.seekDelta(-5.0)
            }

            QQC2.Button {
                highlighted: true
                icon.name: prism.playing ? "media-playback-pause" : "media-playback-start"
                text: prism.playing ? "暂停" : "播放"
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "播放 / 暂停 (Space)"
                onClicked: prism.togglePlaying()
            }

            QQC2.ToolButton {
                icon.name: "media-seek-forward"
                text: "+5s"
                display: QQC2.AbstractButton.IconOnly
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "快进 5 秒 (→)"
                onClicked: prism.seekDelta(5.0)
            }

            QQC2.Label {
                Layout.leftMargin: Kirigami.Units.smallSpacing
                Layout.rightMargin: Kirigami.Units.smallSpacing
                text: prism.formatTime(prism.currentTimeSec) + " / " + prism.formatTime(prism.durationSec)
                font.family: "monospace"
                font.weight: Font.Medium
            }

            Kirigami.Separator {
                Layout.preferredHeight: 20
            }

            // Export Range In / Out Markers
            QQC2.ToolButton {
                icon.name: "go-first"
                text: "起点 I"
                display: QQC2.AbstractButton.TextBesideIcon
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "将当前位置设为导出起点 (快捷键 I)"
                onClicked: prism.setRangeInAtCurrent()
            }

            QQC2.ToolButton {
                icon.name: "go-last"
                text: "终点 O"
                display: QQC2.AbstractButton.TextBesideIcon
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "将当前位置设为导出终点 (快捷键 O)"
                onClicked: prism.setRangeOutAtCurrent()
            }

            QQC2.ToolButton {
                visible: prism.rangeActive
                icon.name: "edit-clear"
                text: "清选区"
                display: QQC2.AbstractButton.TextBesideIcon
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "清除时间轴导出选区"
                onClicked: prism.clearRange()
            }

            Item { Layout.fillWidth: true }

            // Volume Controls
            QQC2.ToolButton {
                icon.name: prism.volume <= 0.001
                    ? "audio-volume-muted"
                    : (prism.volume < 0.5 ? "audio-volume-medium" : "audio-volume-high")
                display: QQC2.AbstractButton.IconOnly
                property real _savedVol: 0.85
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: prism.volume <= 0.001 ? "取消静音" : "静音"
                onClicked: {
                    if (prism.volume > 0.001) {
                        _savedVol = prism.volume
                        prism.setVolume(0.0)
                    } else {
                        prism.setVolume(_savedVol > 0.05 ? _savedVol : 0.85)
                    }
                }
            }

            QQC2.Slider {
                id: volSlider
                Layout.preferredWidth: 108
                from: 0.0
                to: 1.0
                value: prism.volume
                onMoved: prism.setVolume(Math.round(value * 100) / 100)
            }

            QQC2.Label {
                Layout.preferredWidth: 36
                text: Math.round(prism.volume * 100) + "%"
                font.family: "monospace"
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                color: Kirigami.Theme.disabledTextColor
                horizontalAlignment: Text.AlignRight
            }
        }
    }
}
