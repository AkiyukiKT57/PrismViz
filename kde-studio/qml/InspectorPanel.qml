import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Rectangle {
    id: root

    Kirigami.Theme.colorSet: Kirigami.Theme.Window
    Kirigami.Theme.inherit: false
    color: Kirigami.Theme.backgroundColor

    property int currentTab: 0
    readonly property int exportWidth: tabExport.exportWidth
    readonly property int exportHeight: tabExport.exportHeight

    function focusExportTab() {
        currentTab = 5
    }

    readonly property var tabSpecs: [
        { label: "3D载体", icon: "media-optical" },
        { label: "背景",   icon: "image-x-generic" },
        { label: "歌词",   icon: "view-media-lyrics" },
        { label: "频谱",   icon: "view-media-visualization" },
        { label: "特效",   icon: "color-management" },
        { label: "导出",   icon: "document-export" }
    ]

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Top KDE Gears Category Strip (6 Icon+Label Tabs)
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 54
            Kirigami.Theme.colorSet: Kirigami.Theme.Header
            Kirigami.Theme.inherit: false
            color: Kirigami.Theme.backgroundColor

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Kirigami.Units.smallSpacing
                anchors.rightMargin: Kirigami.Units.smallSpacing
                spacing: 2

                Repeater {
                    model: root.tabSpecs
                    delegate: QQC2.ToolButton {
                        required property var modelData
                        required property int index

                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.topMargin: 4
                        Layout.bottomMargin: 4
                        checkable: true
                        checked: root.currentTab === index
                        display: QQC2.AbstractButton.TextUnderIcon
                        icon.name: modelData.icon
                        icon.width: 16
                        icon.height: 16
                        text: modelData.label
                        font.pointSize: Math.max(7.5, Kirigami.Theme.smallFont.pointSize - 0.5)
                        onClicked: root.currentTab = index
                    }
                }
            }

            Kirigami.Separator {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
            }
        }

        // Stacked Scrollable FormCard Pages
        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: root.currentTab

            TabStage3D {}
            TabBackground {}
            TabInfoLyrics {}
            TabSpectrumDsp {}
            TabParticlesFx {}
            TabExport { id: tabExport }
        }
    }
}
