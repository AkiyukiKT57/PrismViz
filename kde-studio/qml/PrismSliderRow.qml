import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

FormCard.FormSliderDelegate {
    id: root

    required property string section
    required property string paramKey
    property int arrayIndex: -1
    property real defaultValue: 0.0
    property real quantStep: 0.01
    property int decimals: 2
    property string suffix: ""
    property bool integerMode: false
    property bool _syncing: false

    // Keep underlying QSlider stepSize at 0 so qqc2-desktop-style Breeze renders
    // sleek tickless grooves for continuous sliders; quantize cleanly in onMoved.
    stepSize: 0

    function snapValue(v) {
        if (integerMode) {
            return Math.round(v)
        }
        if (quantStep > 0) {
            return Math.round(v / quantStep) * quantStep
        }
        return v
    }

    function formatValue(v) {
        const sv = snapValue(v)
        if (integerMode) {
            return Math.round(sv).toString() + suffix
        }
        return Number(sv).toFixed(decimals) + suffix
    }

    function syncFromEngine() {
        _syncing = true
        if (arrayIndex >= 0) {
            value = Number(prism.getArrayParam(section, paramKey, arrayIndex, defaultValue))
        } else {
            value = Number(prism.getParam(section, paramKey, defaultValue))
        }
        _syncing = false
    }

    function pushValue(v) {
        if (_syncing) return
        const sv = snapValue(v)
        if (arrayIndex >= 0) {
            prism.setArrayParam(section, paramKey, arrayIndex, sv)
        } else if (integerMode) {
            prism.setParam(section, paramKey, Math.round(sv))
        } else {
            prism.setParam(section, paramKey, sv)
        }
    }

    valueText: formatValue(value)

    trailing: QQC2.ToolButton {
        icon.name: "edit-undo"
        display: QQC2.AbstractButton.IconOnly
        flat: true
        implicitWidth: Kirigami.Units.iconSizes.smallMedium + 6
        implicitHeight: Kirigami.Units.iconSizes.smallMedium + 6
        readonly property bool isModified: Math.abs(root.snapValue(root.value) - root.defaultValue) > Math.max(0.0005, root.quantStep * 0.45)
        opacity: isModified ? 0.92 : 0.25
        enabled: isModified
        QQC2.ToolTip.visible: hovered
        QQC2.ToolTip.delay: 450
        QQC2.ToolTip.text: "恢复默认 (" + root.formatValue(root.defaultValue) + ")"
        onClicked: {
            root.value = root.defaultValue
            root.pushValue(root.defaultValue)
        }
    }

    onMoved: {
        pushValue(value)
    }

    Component.onCompleted: syncFromEngine()

    Connections {
        target: prism
        function onSceneRevisionChanged() {
            root.syncFromEngine()
        }
    }
}
