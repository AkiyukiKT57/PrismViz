import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

QQC2.ScrollView {
    id: root
    clip: true
    QQC2.ScrollBar.horizontal.policy: QQC2.ScrollBar.AlwaysOff

    property bool _syncing: false

    readonly property var styleModel: [
        { text: "悬浮玻璃板 (GlassSlab)", value: "GlassSlab" },
        { text: "透明 CD 盒 (CdJewel)", value: "CdJewel" },
        { text: "黑胶唱片封套 (VinylSleeve)", value: "VinylSleeve" },
        { text: "复古透明磁带 (RetroCassette)", value: "RetroCassette" }
    ]

    function syncAll() {
        _syncing = true
        enabledSwitch.checked = Boolean(prism.getParam("stage3d", "enabled", true))
        const st = String(prism.getParam("stage3d", "style", "GlassSlab"))
        const idx = styleModel.findIndex(m => m.value === st)
        styleCombo.currentIndex = idx >= 0 ? idx : 0
        tintPicker.color = prism.getColorParam("stage3d", "glass_tint", "#70c8ff")
        _syncing = false
    }

    Component.onCompleted: syncAll()
    Connections {
        target: prism
        function onSceneRevisionChanged() { root.syncAll() }
    }

    ColumnLayout {
        width: root.availableWidth
        spacing: 0

        FormCard.FormHeader { title: "载体形态与空间姿态" }
        KdeFormCard {
            FormCard.FormSwitchDelegate {
                id: enabledSwitch
                text: "启用 3D 专辑载体"
                description: "透视投影 3D 亚克力玻璃、CD 盒、黑胶封套或复古卡带"
                onToggled: if (!root._syncing) prism.setParam("stage3d", "enabled", checked)
            }

            FormCard.FormComboBoxDelegate {
                id: styleCombo
                text: "载体形态"
                textRole: "text"
                valueRole: "value"
                model: root.styleModel
                onActivated: function(i) {
                    if (!root._syncing) prism.setParam("stage3d", "style", root.styleModel[i].value)
                }
            }

            PrismSliderRow { label: "水平位置 X"; section: "stage3d"; paramKey: "position"; arrayIndex: 0; from: -1.5; to: 1.5; quantStep: 0.01; defaultValue: -0.63; decimals: 2 }
            PrismSliderRow { label: "垂直位置 Y"; section: "stage3d"; paramKey: "position"; arrayIndex: 1; from: -1.0; to: 1.0; quantStep: 0.01; defaultValue: 0.0; decimals: 2 }
            PrismSliderRow { label: "整体缩放"; section: "stage3d"; paramKey: "scale"; from: 0.3; to: 2.0; quantStep: 0.01; defaultValue: 0.90; decimals: 2; suffix: "x" }
            PrismSliderRow { label: "水平偏航 Yaw"; description: "正值封面朝右斜向展示"; section: "stage3d"; paramKey: "yaw_deg"; from: -55; to: 55; quantStep: 0.5; defaultValue: 24.0; decimals: 1; suffix: "°" }
            PrismSliderRow { label: "俯仰角 Pitch"; section: "stage3d"; paramKey: "pitch_deg"; from: -35; to: 35; quantStep: 0.5; defaultValue: 0.0; decimals: 1; suffix: "°" }
            PrismSliderRow { label: "滚转角 Roll"; section: "stage3d"; paramKey: "roll_deg"; from: -35; to: 35; quantStep: 0.5; defaultValue: 0.0; decimals: 1; suffix: "°" }
        }

        FormCard.FormHeader { title: "玻璃材质与光学折射" }
        KdeFormCard {
            PrismSliderRow { label: "亚克力厚度"; section: "stage3d"; paramKey: "slab_thickness"; from: 0.02; to: 0.35; quantStep: 0.005; defaultValue: 0.14; decimals: 3 }
            PrismSliderRow { label: "边角圆角半径"; section: "stage3d"; paramKey: "corner_radius"; from: 0.0; to: 0.64; quantStep: 0.005; defaultValue: 0.08; decimals: 3 }
            PrismSliderRow { label: "玻璃折射率 IOR"; section: "stage3d"; paramKey: "glass_ior"; from: 1.2; to: 2.0; quantStep: 0.01; defaultValue: 1.48; decimals: 2 }
            PrismSliderRow { label: "侧壁磨砂度"; section: "stage3d"; paramKey: "glass_frosted"; from: 0.0; to: 1.0; quantStep: 0.01; defaultValue: 0.35; decimals: 2 }
            PrismSliderRow { label: "边缘菲涅尔发光"; section: "stage3d"; paramKey: "rim_glow"; from: 0.0; to: 2.0; quantStep: 0.01; defaultValue: 0.90; decimals: 2 }
            PrismSliderRow { label: "斜向玻璃扫光"; section: "stage3d"; paramKey: "specular_sweep"; from: 0.0; to: 2.0; quantStep: 0.01; defaultValue: 0.70; decimals: 2 }

            FormCard.FormColorDelegate {
                id: tintPicker
                text: "玻璃边缘色调"
                onColorChanged: if (!root._syncing) prism.setColorParam("stage3d", "glass_tint", color)
            }
        }

        FormCard.FormHeader { title: "悬浮动态 · 倒影 · 旋转碟片" }
        KdeFormCard {
            PrismSliderRow { label: "悬浮呼吸幅度"; section: "stage3d"; paramKey: "float_amp"; from: 0.0; to: 0.12; quantStep: 0.002; defaultValue: 0.02; decimals: 3 }
            PrismSliderRow { label: "漂浮摆动角度"; section: "stage3d"; paramKey: "float_sway_deg"; from: 0.0; to: 12.0; quantStep: 0.1; defaultValue: 2.5; decimals: 1; suffix: "°" }
            PrismSliderRow { label: "底鼓节拍弹跳"; section: "stage3d"; paramKey: "beat_bounce"; from: 0.0; to: 1.5; quantStep: 0.01; defaultValue: 0.15; decimals: 2 }
            PrismSliderRow { label: "镜面地板倒影"; section: "stage3d"; paramKey: "floor_reflection"; from: 0.0; to: 1.0; quantStep: 0.01; defaultValue: 0.45; decimals: 2 }
            PrismSliderRow { label: "倒影地面距离"; section: "stage3d"; paramKey: "floor_offset"; from: 0.3; to: 1.6; quantStep: 0.01; defaultValue: 0.80; decimals: 2 }
            PrismSliderRow { label: "光盘 / 黑胶抽出量"; section: "stage3d"; paramKey: "disc_extrude"; from: 0.0; to: 1.0; quantStep: 0.01; defaultValue: 0.55; decimals: 2 }
            PrismSliderRow { label: "盘片 / 磁带转速"; section: "stage3d"; paramKey: "disc_rpm"; from: 0.0; to: 120.0; quantStep: 0.5; defaultValue: 33.3; decimals: 1; suffix: " RPM" }
        }

        Item { Layout.preferredHeight: Kirigami.Units.largeSpacing * 2 }
    }
}
