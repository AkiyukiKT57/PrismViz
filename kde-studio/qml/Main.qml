import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import org.prismviz.kde 1.0

Kirigami.ApplicationWindow {
    id: appWindow

    title: (prism.trackTitle.length > 0 ? prism.trackTitle + " — " : "") + "PrismViz"
    width: 1520
    height: 900
    minimumWidth: 1160
    minimumHeight: 680

    property bool showLeftSidebar: true
    property bool showRightInspector: true
    property bool showViewportHud: false
    property bool zenMode: false

    function textInputHasFocus() {
        const item = activeFocusItem
        if (!item) return false
        return item instanceof TextInput || item instanceof TextEdit
    }

    function toggleZenMode() {
        zenMode = !zenMode
        showLeftSidebar = !zenMode
        showRightInspector = !zenMode
    }

    // Authentic KDE Gears Header ToolBar
    header: QQC2.ToolBar {
        id: mainHeader
        Kirigami.Theme.colorSet: Kirigami.Theme.Header
        Kirigami.Theme.inherit: false
        implicitHeight: 48

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: Kirigami.Units.smallSpacing
            anchors.rightMargin: Kirigami.Units.smallSpacing
            spacing: Kirigami.Units.smallSpacing

            QQC2.ToolButton {
                icon.name: appWindow.showLeftSidebar ? "sidebar-collapse-left" : "sidebar-expand-left"
                display: QQC2.AbstractButton.IconOnly
                checkable: true
                checked: appWindow.showLeftSidebar
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "显示 / 隐藏预设与歌词侧边栏"
                onClicked: appWindow.showLeftSidebar = !appWindow.showLeftSidebar
            }

            RowLayout {
                spacing: Kirigami.Units.smallSpacing
                Layout.leftMargin: 2
                Layout.rightMargin: Kirigami.Units.smallSpacing

                Kirigami.Icon {
                    source: "view-media-visualization"
                    Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
                    Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
                }

                Kirigami.Heading {
                    text: "PrismViz"
                    level: 4
                    font.weight: Font.DemiBold
                }
            }

            Kirigami.Separator { Layout.preferredHeight: 22 }

            QQC2.ToolButton {
                icon.name: "document-open"
                text: "打开音频"
                display: QQC2.AbstractButton.TextBesideIcon
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "打开音频文件 (Ctrl+O)"
                onClicked: prism.openAudioDialog()
            }

            QQC2.ToolButton {
                id: mediaMenuBtn
                icon.name: "folder-pictures"
                text: "素材"
                display: QQC2.AbstractButton.TextBesideIcon
                onClicked: mediaMenu.popup(mediaMenuBtn, 0, mediaMenuBtn.height)

                QQC2.Menu {
                    id: mediaMenu
                    QQC2.MenuItem {
                        icon.name: "image-x-generic"
                        text: "加载自定义背景图…"
                        onTriggered: prism.loadBackgroundDialog()
                    }
                    QQC2.MenuItem {
                        icon.name: "edit-clear"
                        text: "清除自定义背景图"
                        onTriggered: prism.clearBackground()
                    }
                    QQC2.MenuSeparator {}
                    QQC2.MenuItem {
                        icon.name: "media-album-cover"
                        text: "替换专辑封面并提取配色…"
                        onTriggered: prism.loadCoverDialog()
                    }
                    QQC2.MenuItem {
                        icon.name: "view-media-lyrics"
                        text: "加载外部同步歌词…"
                        onTriggered: prism.loadLyricsDialog()
                    }
                }
            }

            QQC2.ToolButton {
                id: projectMenuBtn
                icon.name: "document-save"
                text: "工程"
                display: QQC2.AbstractButton.TextBesideIcon
                onClicked: projectMenu.popup(projectMenuBtn, 0, projectMenuBtn.height)

                QQC2.Menu {
                    id: projectMenu
                    QQC2.MenuItem {
                        icon.name: "document-open-folder"
                        text: "打开 .prism.json 工程…"
                        onTriggered: prism.openProjectDialog()
                    }
                    QQC2.MenuItem {
                        icon.name: "document-save"
                        text: "保存 .prism.json 工程… (Ctrl+S)"
                        onTriggered: prism.saveProjectDialog()
                    }
                }
            }

            Item { Layout.fillWidth: true }

            // Clean KDE Segmented Aspect Ratio Switcher
            Rectangle {
                radius: Kirigami.Units.cornerRadius
                color: Kirigami.Theme.alternateBackgroundColor
                border.width: 1
                border.color: Qt.alpha(Kirigami.Theme.textColor, 0.12)
                implicitHeight: 32
                implicitWidth: aspectRow.implicitWidth + 6

                RowLayout {
                    id: aspectRow
                    anchors.centerIn: parent
                    spacing: 2

                    QQC2.ToolButton {
                        text: "16:9"
                        checkable: true
                        checked: prism.aspectLabel === "16:9"
                        implicitHeight: 26
                        onClicked: prism.switchAspect(1280, 720, "16:9")
                    }
                    QQC2.ToolButton {
                        text: "9:16"
                        checkable: true
                        checked: prism.aspectLabel === "9:16"
                        implicitHeight: 26
                        onClicked: prism.switchAspect(540, 960, "9:16")
                    }
                    QQC2.ToolButton {
                        text: "1:1"
                        checkable: true
                        checked: prism.aspectLabel === "1:1"
                        implicitHeight: 26
                        onClicked: prism.switchAspect(720, 720, "1:1")
                    }
                }
            }

            Kirigami.Separator { Layout.preferredHeight: 22 }

            QQC2.ToolButton {
                icon.name: "camera-photo"
                text: "截图 PNG"
                display: QQC2.AbstractButton.TextBesideIcon
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "保存当前帧高清 PNG 快照"
                onClicked: prism.saveSnapshotDialog(inspectorPanel.exportWidth, inspectorPanel.exportHeight)
            }

            QQC2.Button {
                highlighted: true
                icon.name: "document-export"
                text: "导出视频"
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "切换至导出面板配置编码与输出 (Ctrl+E)"
                onClicked: {
                    appWindow.showRightInspector = true
                    inspectorPanel.focusExportTab()
                }
            }

            QQC2.ToolButton {
                icon.name: appWindow.showRightInspector ? "sidebar-collapse-right" : "sidebar-expand-right"
                display: QQC2.AbstractButton.IconOnly
                checkable: true
                checked: appWindow.showRightInspector
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "显示 / 隐藏参数检查器"
                onClicked: appWindow.showRightInspector = !appWindow.showRightInspector
            }

            // Standard KDE Gears Hamburger Overflow Menu
            QQC2.ToolButton {
                id: overflowBtn
                icon.name: "application-menu"
                display: QQC2.AbstractButton.IconOnly
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "主菜单（配色方案、快捷键与关于）"
                onClicked: overflowMenu.popup(overflowBtn, -overflowMenu.width + overflowBtn.width, overflowBtn.height)

                QQC2.Menu {
                    id: overflowMenu

                    QQC2.MenuItem {
                        icon.name: "view-statistics"
                        text: "画布角标 HUD（帧率 / Kick / AGC）"
                        checkable: true
                        checked: appWindow.showViewportHud
                        onTriggered: appWindow.showViewportHud = checked
                    }

                    QQC2.MenuItem {
                        icon.name: "view-fullscreen"
                        text: "专注预览模式 (F11)"
                        checkable: true
                        checked: appWindow.zenMode
                        onTriggered: appWindow.toggleZenMode()
                    }

                    QQC2.MenuSeparator {}

                    QQC2.Menu {
                        id: colorSchemeMenu
                        title: "配色方案"
                        icon.name: "preferences-desktop-color"

                        Instantiator {
                            model: prism.colorSchemesModel
                            delegate: QQC2.MenuItem {
                                required property var modelData
                                text: modelData.name
                                checkable: true
                                checked: prism.activeColorSchemeId === modelData.id
                                onTriggered: prism.activateColorScheme(modelData.id)
                            }
                            onObjectAdded: function(index, obj) { colorSchemeMenu.insertItem(index, obj) }
                            onObjectRemoved: function(index, obj) { colorSchemeMenu.removeItem(obj) }
                        }
                    }

                    QQC2.MenuSeparator {}

                    QQC2.MenuItem {
                        icon.name: "input-keyboard"
                        text: "键盘快捷键"
                        onTriggered: shortcutsDialog.open()
                    }

                    QQC2.MenuItem {
                        icon.name: "help-about"
                        text: "关于 PrismViz"
                        onTriggered: aboutWindow.open()
                    }

                    QQC2.MenuItem {
                        icon.name: "kde"
                        text: "关于 KDE"
                        onTriggered: aboutKdeWindow.open()
                    }

                    QQC2.MenuSeparator {}

                    QQC2.MenuItem {
                        icon.name: "application-exit"
                        text: "退出 (Ctrl+Q)"
                        onTriggered: Qt.quit()
                    }
                }
            }
        }
    }

    // Main 3-Pane KDE Gears SplitView Workspace
    QQC2.SplitView {
        anchors.fill: parent
        orientation: Qt.Horizontal

        handle: Rectangle {
            implicitWidth: 1
            color: Qt.alpha(Kirigami.Theme.textColor, 0.14)
        }

        // Left Pane: 8 Live Presets & Interactive Synced Lyrics
        LeftSidebar {
            id: leftSidebar
            visible: appWindow.showLeftSidebar
            QQC2.SplitView.preferredWidth: 304
            QQC2.SplitView.minimumWidth: 236
            QQC2.SplitView.maximumWidth: 420
            QQC2.SplitView.fillHeight: true
        }

        // Center Pane: InlineMessage + Live GPU Viewport + Waveform & Elisa Transport Bar
        Item {
            QQC2.SplitView.fillWidth: true
            QQC2.SplitView.minimumWidth: 480
            QQC2.SplitView.fillHeight: true

            ColumnLayout {
                anchors.fill: parent
                spacing: 0

                // KDE Kirigami InlineMessage for Status / Export Progress
                Kirigami.InlineMessage {
                    id: statusInline
                    Layout.fillWidth: true
                    Layout.margins: visible ? Kirigami.Units.smallSpacing * 2 : 0
                    Layout.bottomMargin: 0
                    visible: prism.bannerVisible || prism.exportRunning
                    showCloseButton: !prism.exportRunning
                    type: {
                        if (prism.exportRunning) return Kirigami.MessageType.Information
                        if (prism.bannerType === 1) return Kirigami.MessageType.Positive
                        if (prism.bannerType === 2) return Kirigami.MessageType.Warning
                        if (prism.bannerType === 3) return Kirigami.MessageType.Error
                        return Kirigami.MessageType.Information
                    }
                    text: prism.exportRunning
                        ? (prism.exportCancelling
                            ? ("正在终止：" + prism.exportStatusText)
                            : ("正在后台导出：" + prism.exportStatusText + (prism.exportTotalFrames > 0 ? " (" + prism.exportCurrentFrame + " / " + prism.exportTotalFrames + ")" : "")))
                        : prism.bannerText
                    actions: [
                        Kirigami.Action {
                            visible: prism.exportRunning
                            enabled: !prism.exportCancelling
                            icon.name: "process-stop"
                            text: prism.exportCancelling ? "正在终止…" : "强制终止"
                            onTriggered: prism.cancelExport()
                        }
                    ]
                    onVisibleChanged: {
                        if (!visible && prism.bannerVisible) {
                            prism.dismissBanner()
                        }
                    }
                }

                QQC2.ProgressBar {
                    Layout.fillWidth: true
                    Layout.leftMargin: Kirigami.Units.smallSpacing * 2
                    Layout.rightMargin: Kirigami.Units.smallSpacing * 2
                    Layout.topMargin: Kirigami.Units.smallSpacing
                    visible: prism.exportRunning
                    indeterminate: prism.exportTotalFrames <= 0
                    from: 0.0
                    to: 1.0
                    value: prism.exportProgressRatio
                }

                // Live GPU Viewport Stage
                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.margins: Kirigami.Units.smallSpacing * 2

                    PrismViewport {
                        id: gpuViewport
                        anchors.fill: parent
                        stageColor: Kirigami.Theme.alternateBackgroundColor
                        borderColor: Qt.alpha(Kirigami.Theme.textColor, 0.14)
                        cornerRadius: Kirigami.Units.cornerRadius + 2

                        Component.onCompleted: prism.attachViewport(gpuViewport)
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: prism.togglePlaying()
                    }

                    // Optional translucent KDE OSD pills (disabled by default so artwork stays spotless)
                    Rectangle {
                        visible: appWindow.showViewportHud
                        anchors.left: parent.left
                        anchors.top: parent.top
                        anchors.margins: 14
                        radius: Kirigami.Units.cornerRadius
                        color: Qt.alpha(Kirigami.Theme.backgroundColor, 0.78)
                        border.width: 1
                        border.color: Qt.alpha(Kirigami.Theme.textColor, 0.18)
                        implicitWidth: hudLeftLbl.implicitWidth + 16
                        implicitHeight: hudLeftLbl.implicitHeight + 8

                        QQC2.Label {
                            id: hudLeftLbl
                            anchors.centerIn: parent
                            text: prism.aspectLabel + " · " + prism.previewWidth + "×" + prism.previewHeight
                            font.family: "monospace"
                            font.pointSize: Kirigami.Theme.smallFont.pointSize
                        }
                    }

                    Rectangle {
                        visible: appWindow.showViewportHud
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 14
                        radius: Kirigami.Units.cornerRadius
                        color: Qt.alpha(Kirigami.Theme.backgroundColor, 0.78)
                        border.width: 1
                        border.color: Qt.alpha(Kirigami.Theme.textColor, 0.18)
                        implicitWidth: hudRightLbl.implicitWidth + 16
                        implicitHeight: hudRightLbl.implicitHeight + 8

                        QQC2.Label {
                            id: hudRightLbl
                            anchors.centerIn: parent
                            text: Math.round(prism.fps) + " FPS · Kick " + Math.round(prism.beat * 100) + "% · AGC " + prism.agcGain.toFixed(2) + "x"
                            font.family: "monospace"
                            font.pointSize: Kirigami.Theme.smallFont.pointSize
                        }
                    }
                }

                // Waveform Timeline + Elisa-inspired Transport Bar
                TransportBar {
                    Layout.fillWidth: true
                }
            }
        }

        // Right Pane: FormCard 6-Category Parameter Inspector
        InspectorPanel {
            id: inspectorPanel
            visible: appWindow.showRightInspector
            QQC2.SplitView.preferredWidth: 392
            QQC2.SplitView.minimumWidth: 330
            QQC2.SplitView.maximumWidth: 480
            QQC2.SplitView.fillHeight: true
        }
    }

    // Native KDE FormCard Dialogs (Shortcuts / About PrismViz / About KDE)
    FormCard.FormCardDialog {
        id: shortcutsDialog
        title: "键盘快捷键"
        standardButtons: QQC2.Dialog.Close

        FormCard.FormTextDelegate { text: "播放 / 暂停"; description: "Space（空格键）" }
        FormCard.FormDelegateSeparator {}
        FormCard.FormTextDelegate { text: "快退 / 快进 5 秒"; description: "← / → 方向键" }
        FormCard.FormDelegateSeparator {}
        FormCard.FormTextDelegate { text: "设置导出起点 / 终点"; description: "I / O" }
        FormCard.FormDelegateSeparator {}
        FormCard.FormTextDelegate { text: "打开音频 / 保存工程"; description: "Ctrl+O / Ctrl+S" }
        FormCard.FormDelegateSeparator {}
        FormCard.FormTextDelegate { text: "前往导出设置 / 专注预览"; description: "Ctrl+E / F11" }
    }

    QQC2.Dialog {
        id: aboutWindow
        title: "关于 PrismViz"
        modal: true
        anchors.centerIn: parent
        width: Math.min(540, appWindow.width - 80)
        height: Math.min(560, appWindow.height - 80)
        standardButtons: QQC2.Dialog.Close
        padding: 0

        contentItem: FormCard.AboutPage {
            padding: Kirigami.Units.largeSpacing
        }
    }

    QQC2.Dialog {
        id: aboutKdeWindow
        title: "关于 KDE"
        modal: true
        anchors.centerIn: parent
        width: Math.min(540, appWindow.width - 80)
        height: Math.min(520, appWindow.height - 80)
        standardButtons: QQC2.Dialog.Close
        padding: 0

        contentItem: FormCard.AboutKDEPage {
            padding: Kirigami.Units.largeSpacing
        }
    }

    // Desktop Keyboard Shortcuts
    Shortcut {
        sequence: "Space"
        enabled: !appWindow.textInputHasFocus()
        onActivated: prism.togglePlaying()
    }
    Shortcut {
        sequence: "Left"
        enabled: !appWindow.textInputHasFocus()
        onActivated: prism.seekDelta(-5.0)
    }
    Shortcut {
        sequence: "Right"
        enabled: !appWindow.textInputHasFocus()
        onActivated: prism.seekDelta(5.0)
    }
    Shortcut {
        sequence: "I"
        enabled: !appWindow.textInputHasFocus()
        onActivated: prism.setRangeInAtCurrent()
    }
    Shortcut {
        sequence: "O"
        enabled: !appWindow.textInputHasFocus()
        onActivated: prism.setRangeOutAtCurrent()
    }
    Shortcut {
        sequence: "Ctrl+O"
        onActivated: prism.openAudioDialog()
    }
    Shortcut {
        sequence: "Ctrl+S"
        onActivated: prism.saveProjectDialog()
    }
    Shortcut {
        sequence: "Ctrl+E"
        onActivated: {
            appWindow.showRightInspector = true
            inspectorPanel.focusExportTab()
        }
    }
    Shortcut {
        sequence: "F11"
        onActivated: appWindow.toggleZenMode()
    }
    Shortcut {
        sequence: "Ctrl+Q"
        onActivated: Qt.quit()
    }
}
