import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Rectangle {
    id: root

    Kirigami.Theme.colorSet: Kirigami.Theme.View
    Kirigami.Theme.inherit: false
    color: Kirigami.Theme.backgroundColor

    property int currentTab: 0

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Top KDE Sidebar Navigation Switcher
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 44
            Kirigami.Theme.colorSet: Kirigami.Theme.Header
            Kirigami.Theme.inherit: false
            color: Kirigami.Theme.backgroundColor

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Kirigami.Units.smallSpacing * 2
                anchors.rightMargin: Kirigami.Units.smallSpacing * 2
                spacing: Kirigami.Units.smallSpacing

                QQC2.ToolButton {
                    Layout.fillWidth: true
                    checkable: true
                    checked: root.currentTab === 0
                    icon.name: "view-media-visualization"
                    text: "视觉预设 (" + prism.presetsModel.length + ")"
                    onClicked: root.currentTab = 0
                }

                QQC2.ToolButton {
                    Layout.fillWidth: true
                    checkable: true
                    checked: root.currentTab === 1
                    icon.name: "view-media-lyrics"
                    text: "同步歌词 (" + prism.lyricsModel.length + ")"
                    onClicked: root.currentTab = 1
                }
            }

            Kirigami.Separator {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
            }
        }

        // Stacked Sidebar Content
        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: root.currentTab

            // Tab 0: 8 Live-Rendered Preset Cards
            QQC2.ScrollView {
                id: presetScroll
                clip: true
                QQC2.ScrollBar.horizontal.policy: QQC2.ScrollBar.AlwaysOff

                ListView {
                    id: presetList
                    model: prism.presetsModel
                    spacing: Kirigami.Units.smallSpacing
                    topMargin: Kirigami.Units.smallSpacing * 2
                    bottomMargin: Kirigami.Units.smallSpacing * 2
                    leftMargin: Kirigami.Units.smallSpacing * 2
                    rightMargin: Kirigami.Units.smallSpacing * 2

                    delegate: QQC2.ItemDelegate {
                        id: cardDelegate
                        required property var modelData
                        readonly property bool isActive: prism.activePreset === modelData.slug

                        width: presetList.width - presetList.leftMargin - presetList.rightMargin
                        implicitHeight: 68
                        padding: Kirigami.Units.smallSpacing + 2
                        highlighted: isActive
                        hoverEnabled: true

                        onClicked: prism.applyPreset(modelData.slug)

                        background: Rectangle {
                            radius: Kirigami.Units.cornerRadius
                            color: cardDelegate.isActive
                                ? Qt.alpha(Kirigami.Theme.highlightColor, 0.18)
                                : (cardDelegate.hovered ? Qt.alpha(Kirigami.Theme.hoverColor, 0.10) : Kirigami.Theme.alternateBackgroundColor)
                            border.width: 1
                            border.color: cardDelegate.isActive
                                ? Kirigami.Theme.highlightColor
                                : Qt.alpha(Kirigami.Theme.textColor, 0.10)

                            // Authentic Kirigami accent selection pill on left edge
                            Rectangle {
                                visible: cardDelegate.isActive
                                width: 3
                                radius: 2
                                color: Kirigami.Theme.highlightColor
                                anchors.left: parent.left
                                anchors.leftMargin: 2
                                anchors.top: parent.top
                                anchors.topMargin: 8
                                anchors.bottom: parent.bottom
                                anchors.bottomMargin: 8
                            }
                        }

                        contentItem: RowLayout {
                            spacing: Kirigami.Units.largeSpacing

                            // 16:9 Live GPU-Rendered Thumbnail
                            Rectangle {
                                Layout.preferredWidth: 86
                                Layout.preferredHeight: 48
                                Layout.leftMargin: 2
                                radius: Math.max(3, Kirigami.Units.cornerRadius - 1)
                                color: Qt.darker(Kirigami.Theme.backgroundColor, 1.35)
                                border.width: 1
                                border.color: cardDelegate.isActive
                                    ? Kirigami.Theme.highlightColor
                                    : Qt.alpha(Kirigami.Theme.textColor, 0.16)
                                clip: true

                                Image {
                                    anchors.fill: parent
                                    anchors.margins: 1
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: false
                                    cache: false
                                    smooth: true
                                    source: "image://prismthumbs/" + cardDelegate.modelData.slug + "?v=" + prism.thumbRevision
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 2

                                QQC2.Label {
                                    Layout.fillWidth: true
                                    text: cardDelegate.modelData.title
                                    font.weight: cardDelegate.isActive ? Font.DemiBold : Font.Medium
                                    font.pointSize: Kirigami.Theme.defaultFont.pointSize
                                    color: cardDelegate.isActive ? Kirigami.Theme.highlightColor : Kirigami.Theme.textColor
                                    elide: Text.ElideRight
                                }

                                QQC2.Label {
                                    Layout.fillWidth: true
                                    text: cardDelegate.modelData.subtitle
                                    font.pointSize: Math.max(7.5, Kirigami.Theme.smallFont.pointSize - 0.5)
                                    color: Kirigami.Theme.disabledTextColor
                                    elide: Text.ElideRight
                                }
                            }
                        }
                    }
                }
            }

            // Tab 1: Interactive Synced Lyrics Panel
            ColumnLayout {
                spacing: 0

                // Track Metadata Header Card
                Rectangle {
                    Layout.fillWidth: true
                    Layout.margins: Kirigami.Units.smallSpacing * 2
                    Layout.preferredHeight: metaCol.implicitHeight + Kirigami.Units.largeSpacing * 2
                    radius: Kirigami.Units.cornerRadius
                    color: Kirigami.Theme.alternateBackgroundColor
                    border.width: 1
                    border.color: Qt.alpha(Kirigami.Theme.textColor, 0.10)

                    ColumnLayout {
                        id: metaCol
                        anchors.fill: parent
                        anchors.margins: Kirigami.Units.largeSpacing
                        spacing: 3

                        QQC2.Label {
                            Layout.fillWidth: true
                            text: prism.trackTitle
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                        }

                        QQC2.Label {
                            Layout.fillWidth: true
                            text: prism.trackArtist + (prism.trackAlbum.length > 0 ? " · " + prism.trackAlbum : "")
                            font.pointSize: Kirigami.Theme.smallFont.pointSize
                            color: Kirigami.Theme.disabledTextColor
                            elide: Text.ElideRight
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: Kirigami.Units.smallSpacing

                            Rectangle {
                                radius: 4
                                color: Qt.alpha(Kirigami.Theme.highlightColor, 0.16)
                                implicitHeight: badgeLbl.implicitHeight + 4
                                implicitWidth: badgeLbl.implicitWidth + 10
                                QQC2.Label {
                                    id: badgeLbl
                                    anchors.centerIn: parent
                                    text: prism.formatBadge
                                    font.pointSize: Math.max(7.5, Kirigami.Theme.smallFont.pointSize - 0.5)
                                    font.weight: Font.Medium
                                    color: Kirigami.Theme.highlightColor
                                }
                            }

                            Item { Layout.fillWidth: true }

                            QQC2.ToolButton {
                                icon.name: "document-open"
                                text: "导入歌词"
                                display: QQC2.AbstractButton.TextBesideIcon
                                flat: true
                                onClicked: prism.loadLyricsDialog()
                            }
                        }
                    }
                }

                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    Kirigami.PlaceholderMessage {
                        anchors.centerIn: parent
                        width: parent.width - Kirigami.Units.largeSpacing * 4
                        visible: prism.lyricsModel.length === 0
                        icon.name: "view-media-lyrics"
                        text: "当前音频暂无同步歌词"
                        explanation: "支持 ELRC 逐字、LRC、YRC、QRC、TTML、SRT 与 ASS 双语格式"
                        helpfulAction: Kirigami.Action {
                            icon.name: "document-open"
                            text: "加载外部歌词文件…"
                            onTriggered: prism.loadLyricsDialog()
                        }
                    }

                    QQC2.ScrollView {
                        anchors.fill: parent
                        visible: prism.lyricsModel.length > 0
                        clip: true
                        QQC2.ScrollBar.horizontal.policy: QQC2.ScrollBar.AlwaysOff

                        ListView {
                            id: lyricList
                            model: prism.lyricsModel
                            spacing: 4
                            topMargin: Kirigami.Units.smallSpacing
                            bottomMargin: Kirigami.Units.largeSpacing
                            leftMargin: Kirigami.Units.smallSpacing * 2
                            rightMargin: Kirigami.Units.smallSpacing * 2

                            Connections {
                                target: prism
                                function onActiveLyricIndexChanged() {
                                    if (prism.activeLyricIndex >= 0 && prism.activeLyricIndex < lyricList.count) {
                                        lyricList.positionViewAtIndex(prism.activeLyricIndex, ListView.Center)
                                    }
                                }
                            }

                            delegate: QQC2.ItemDelegate {
                                id: lyrItem
                                required property var modelData
                                required property int index
                                readonly property bool isCurrent: prism.activeLyricIndex === index

                                width: lyricList.width - lyricList.leftMargin - lyricList.rightMargin
                                padding: Kirigami.Units.smallSpacing + 2
                                highlighted: isCurrent
                                onClicked: prism.seek(modelData.startSec)

                                background: Rectangle {
                                    radius: Kirigami.Units.cornerRadius
                                    color: lyrItem.isCurrent
                                        ? Qt.alpha(Kirigami.Theme.highlightColor, 0.18)
                                        : (lyrItem.hovered ? Qt.alpha(Kirigami.Theme.hoverColor, 0.08) : "transparent")
                                    border.width: lyrItem.isCurrent ? 1 : 0
                                    border.color: Qt.alpha(Kirigami.Theme.highlightColor, 0.6)
                                }

                                contentItem: ColumnLayout {
                                    spacing: 2

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: Kirigami.Units.smallSpacing

                                        QQC2.Label {
                                            text: lyrItem.modelData.timeStr
                                            font.family: "monospace"
                                            font.pointSize: Math.max(7.5, Kirigami.Theme.smallFont.pointSize - 0.5)
                                            color: lyrItem.isCurrent ? Kirigami.Theme.highlightColor : Kirigami.Theme.disabledTextColor
                                        }

                                        Item { Layout.fillWidth: true }

                                        QQC2.Label {
                                            visible: lyrItem.modelData.hasWords
                                            text: "逐字"
                                            font.pointSize: Math.max(7, Kirigami.Theme.smallFont.pointSize - 1)
                                            color: Kirigami.Theme.positiveTextColor
                                        }
                                    }

                                    QQC2.Label {
                                        Layout.fillWidth: true
                                        text: lyrItem.modelData.text
                                        wrapMode: Text.Wrap
                                        font.weight: lyrItem.isCurrent ? Font.DemiBold : Font.Normal
                                        color: lyrItem.isCurrent ? Kirigami.Theme.textColor : Qt.alpha(Kirigami.Theme.textColor, 0.84)
                                    }

                                    QQC2.Label {
                                        Layout.fillWidth: true
                                        visible: lyrItem.modelData.translation.length > 0
                                        text: lyrItem.modelData.translation
                                        wrapMode: Text.Wrap
                                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                                        color: Kirigami.Theme.disabledTextColor
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Bottom Compact Live DSP Telemetry Card (Authentic KDE Status Strip)
        Kirigami.Separator { Layout.fillWidth: true }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 62
            Kirigami.Theme.colorSet: Kirigami.Theme.Header
            Kirigami.Theme.inherit: false
            color: Kirigami.Theme.backgroundColor

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: Kirigami.Units.smallSpacing * 2
                spacing: 5

                RowLayout {
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.smallSpacing

                    QQC2.Label {
                        text: "底鼓 Kick"
                        font.pointSize: Math.max(8, Kirigami.Theme.smallFont.pointSize)
                        color: Kirigami.Theme.disabledTextColor
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 6
                        radius: 3
                        color: Qt.alpha(Kirigami.Theme.textColor, 0.12)
                        clip: true

                        Rectangle {
                            height: parent.height
                            width: parent.width * Math.min(1.0, Math.max(0.0, prism.beat))
                            radius: 3
                            color: Kirigami.Theme.highlightColor
                        }
                    }

                    QQC2.Label {
                        text: Math.round(prism.beat * 100) + "%"
                        font.family: "monospace"
                        font.pointSize: Math.max(8, Kirigami.Theme.smallFont.pointSize)
                        Layout.preferredWidth: 34
                        horizontalAlignment: Text.AlignRight
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.largeSpacing

                    QQC2.Label {
                        text: "低" + Math.round(prism.bass * 100) + "% · 中" + Math.round(prism.mid * 100) + "% · 高" + Math.round(prism.treble * 100) + "%"
                        font.family: "monospace"
                        font.pointSize: Math.max(7.5, Kirigami.Theme.smallFont.pointSize - 0.5)
                        color: Kirigami.Theme.disabledTextColor
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                    }

                    QQC2.Label {
                        text: "AGC " + prism.agcGain.toFixed(2) + "x"
                        font.family: "monospace"
                        font.pointSize: Math.max(7.5, Kirigami.Theme.smallFont.pointSize - 0.5)
                        color: Kirigami.Theme.positiveTextColor
                    }
                }
            }
        }
    }
}
